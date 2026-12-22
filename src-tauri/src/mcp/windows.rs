//! A named pipe only the current user can open. Pipe names are visible to every account and free
//! for anyone to take, so the client also checks who owns the pipe before it sends anything.
use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::null_mut;
use std::time::Duration;
use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_ACCESS_DENIED, ERROR_PIPE_BUSY, HANDLE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// `sid` must point at a valid SID.
unsafe fn sid_string(sid: PSID) -> io::Result<String> {
    let mut raw = null_mut();
    check(ConvertSidToStringSidW(sid, &mut raw))?;
    let len = (0..).take_while(|&i| *raw.add(i) != 0).count();
    let text = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
    LocalFree(raw.cast());
    Ok(text)
}

fn current_user() -> io::Result<String> {
    unsafe {
        let mut token: HANDLE = null_mut();
        check(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY,
            &mut token,
        ))?;
        // A TOKEN_USER followed by its SID, which is at most 68 bytes. u64 keeps it aligned.
        let mut info = [0u64; 16];
        let mut len = 0;
        let read = check(GetTokenInformation(
            token,
            TokenUser,
            info.as_mut_ptr().cast(),
            std::mem::size_of_val(&info) as u32,
            &mut len,
        ));
        CloseHandle(token);
        read?;
        sid_string((*info.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

fn owner(pipe: &impl AsRawHandle) -> io::Result<String> {
    unsafe {
        let mut sid: PSID = null_mut();
        let mut descriptor = null_mut();
        let code = GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut sid,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let text = sid_string(sid);
        LocalFree(descriptor);
        text
    }
}

/// Every user and data directory has its own pipe. The directory is not resolved on disk: packaged
/// clients see a redirected %LOCALAPPDATA% and would end up with another name.
fn pipe_name(user: &str, data: &Path) -> io::Result<String> {
    let data = std::path::absolute(data)?;
    let data = data.to_string_lossy().to_lowercase();
    // FNV-1a, because the name must not change between builds.
    let hash = data
        .trim_end_matches('\\')
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    Ok(format!(r"\\.\pipe\stackdock-mcp-{user}-{hash:016x}"))
}

fn create(name: &str, user: &str, first: bool) -> io::Result<NamedPipeServer> {
    // Owned by the user even when running as administrator, and nobody else has access.
    let sddl: Vec<u16> = format!("O:{user}D:P(A;;GA;;;{user})\0")
        .encode_utf16()
        .collect();
    unsafe {
        let mut descriptor: *mut c_void = null_mut();
        check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        ))?;
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let pipe = ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(name, (&raw mut attributes).cast());
        LocalFree(descriptor);
        pipe
    }
}

pub(super) struct Listener {
    name: String,
    user: String,
    next: NamedPipeServer,
}

impl Listener {
    pub(super) fn bind(data: &Path) -> io::Result<Self> {
        let user = current_user()?;
        let name = pipe_name(&user, data)?;
        let denied = |e: &io::Error| e.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32);
        let mut next = create(&name, &user, true);
        // Right after turning it off, the last connections may still be closing.
        for _ in 0..20 {
            if !next.as_ref().is_err_and(denied) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
            next = create(&name, &user, true);
        }
        match next {
            Ok(next) => Ok(Self { name, user, next }),
            Err(e) if denied(&e) => Err(super::already_running()),
            Err(e) => Err(e),
        }
    }

    pub(super) async fn accept(&mut self) -> io::Result<NamedPipeServer> {
        if let Err(err) = self.next.connect().await {
            // The client left before it was accepted. Make the instance usable again.
            let _ = self.next.disconnect();
            return Err(err);
        }
        let next = create(&self.name, &self.user, false)?;
        Ok(std::mem::replace(&mut self.next, next))
    }
}

/// The pipe disappears with its last handle.
pub(super) fn cleanup(_data: &Path) {}

pub(super) async fn connect(data: &Path) -> io::Result<NamedPipeClient> {
    let user = current_user()?;
    let name = pipe_name(&user, data)?;
    let pipe = loop {
        match ClientOptions::new().open(&name) {
            // Every instance is taken. The caller limits the total time.
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            other => break other?,
        }
    };
    if owner(&pipe)? != user {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "The StackDock pipe belongs to another user",
        ));
    }
    Ok(pipe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Security::Authorization::ConvertSecurityDescriptorToStringSecurityDescriptorW;
    use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;

    /// Frees `descriptor`, which must be valid.
    unsafe fn access_text(descriptor: *mut c_void) -> String {
        let mut raw = null_mut();
        check(ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut raw,
            null_mut(),
        ))
        .unwrap();
        let len = (0..).take_while(|&i| *raw.add(i) != 0).count();
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
        LocalFree(raw.cast());
        LocalFree(descriptor);
        text
    }

    fn access(pipe: &impl AsRawHandle) -> String {
        unsafe {
            let mut descriptor = null_mut();
            let code = GetSecurityInfo(
                pipe.as_raw_handle(),
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                &mut descriptor,
            );
            assert_eq!(code, 0);
            access_text(descriptor)
        }
    }

    /// Full access for `user` and nobody else, written the way Windows does: it abbreviates
    /// well-known accounts such as the built-in Administrator.
    fn access_for_only(user: &str) -> String {
        let sddl: Vec<u16> = format!("D:P(A;;FA;;;{user})\0").encode_utf16().collect();
        unsafe {
            let mut descriptor = null_mut();
            check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            ))
            .unwrap();
            access_text(descriptor)
        }
    }

    #[tokio::test]
    async fn only_the_current_user_has_access() {
        let dir = tempfile::tempdir().unwrap();
        let mut listener = Listener::bind(dir.path()).unwrap();
        let user = current_user().unwrap();
        assert!(user.starts_with("S-1-"));
        let (client, server) = tokio::join!(connect(dir.path()), listener.accept());
        // The first instance and the one that replaced it.
        for pipe in [&server.unwrap(), &listener.next] {
            assert_eq!(owner(pipe).unwrap(), user);
            assert_eq!(access(pipe), access_for_only(&user));
        }
        client.unwrap();
        // The comparison notices other accounts.
        let open = ServerOptions::new().create(r"\\.\pipe\stackdock-mcp-test-default");
        assert_ne!(access(&open.unwrap()), access_for_only(&user));
    }

    #[tokio::test]
    async fn a_taken_pipe_name_is_not_shared() {
        let dir = tempfile::tempdir().unwrap();
        let name = pipe_name(&current_user().unwrap(), dir.path()).unwrap();
        let taken = ServerOptions::new().create(&name).unwrap();
        let err = Listener::bind(dir.path()).err().unwrap();
        assert_eq!(err.kind(), io::ErrorKind::AddrInUse);
        drop(taken);
        Listener::bind(dir.path()).unwrap();
    }

    #[tokio::test]
    async fn a_client_that_leaves_early_does_not_block_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let mut listener = Listener::bind(dir.path()).unwrap();
        drop(connect(dir.path()).await.unwrap());
        let _ = listener.accept().await;
        let (client, server) = tokio::join!(connect(dir.path()), listener.accept());
        assert!(client.is_ok() && server.is_ok());
    }

    #[test]
    fn the_name_depends_on_the_user_and_the_directory_only() {
        let name = |user, dir: &str| pipe_name(user, Path::new(dir)).unwrap();
        assert_eq!(name("a", r"C:\Data"), name("a", r"c:/data\"));
        assert_ne!(name("a", r"C:\Data"), name("a", r"C:\Data2"));
        assert_ne!(name("a", r"C:\Data"), name("b", r"C:\Data"));
    }
}
