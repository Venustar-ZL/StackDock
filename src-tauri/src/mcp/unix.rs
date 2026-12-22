//! A socket in a directory only the current user can open.
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use tokio::net::{UnixListener, UnixStream};

fn private_dir(data: &Path) -> io::Result<PathBuf> {
    let dir = data.join("ipc");
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        other => other?,
    }
    let metadata = dir.symlink_metadata()?;
    if !metadata.is_dir()
        || metadata.mode() & 0o077 != 0
        || metadata.uid() != unsafe { libc::geteuid() }
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "StackDock IPC needs a private directory (0700)",
        ));
    }
    Ok(dir)
}

pub(super) struct Listener(UnixListener);

impl Listener {
    pub(super) fn bind(data: &Path) -> io::Result<Self> {
        let path = private_dir(data)?.join("mcp.sock");
        if path.exists() {
            match std::os::unix::net::UnixStream::connect(&path) {
                Ok(_) => return Err(super::already_running()),
                Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                    std::fs::remove_file(&path)?
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        UnixListener::bind(path).map(Self)
    }

    pub(super) async fn accept(&mut self) -> io::Result<UnixStream> {
        self.0.accept().await.map(|(stream, _)| stream)
    }
}

pub(super) fn cleanup(data: &Path) {
    // A socket file left behind is harmless: enabling again replaces it.
    let _ = std::fs::remove_file(data.join("ipc").join("mcp.sock"));
}

pub(super) async fn connect(data: &Path) -> io::Result<UnixStream> {
    UnixStream::connect(private_dir(data)?.join("mcp.sock")).await
}
