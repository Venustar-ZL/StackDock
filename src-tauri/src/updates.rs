//! Checks GitHub for a newer stable release and installs it once the user agrees.

use crate::{
    error::{AppError, AppResult},
    i18n::{is_en, tr},
    state::AppState,
};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::Notify;

const LATEST: &str = "https://api.github.com/repos/Venustar-ZL/StackDock/releases/latest";
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Everything after this line in a release body is about downloading, not about changes.
const NOTES_END: &str = "<!-- downloads -->";
/// Set while an update restarts the app, so that the new version opens its window.
const RESTART_KEY: &str = "updated_from";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Update {
    version: String,
    available: bool,
    notes: String,
    url: String,
    /// Whether this copy can update itself. Otherwise the user downloads it from `url`.
    installable: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    Downloading,
    Installing,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateStatus {
    /// A release newer than this one.
    update: Option<Update>,
    phase: Phase,
    downloaded: u64,
    total: Option<u64>,
    error: Option<String>,
}

#[derive(Default)]
pub struct Updates {
    status: Mutex<UpdateStatus>,
    cancel: Notify,
}

impl Updates {
    fn lock(&self) -> MutexGuard<'_, UpdateStatus> {
        self.status.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn change(app: &AppHandle, edit: impl FnOnce(&mut UpdateStatus)) {
    let status = {
        let updates = app.state::<Updates>();
        let mut status = updates.lock();
        edit(&mut status);
        status.clone()
    };
    let _ = app.emit("update-status", status);
}

/// The newer release found by the last check, for the tray menu.
pub(crate) fn available_version(app: &AppHandle) -> Option<String> {
    let updates = app.try_state::<Updates>()?;
    let status = updates.lock();
    status.update.as_ref().map(|update| update.version.clone())
}

/// The part of a release body that describes changes, in the interface language when it has both.
fn release_notes(body: &str, english: bool) -> String {
    let changes = body.split(NOTES_END).next().unwrap_or_default();
    let text = match changes.split_once("### English") {
        Some((_, en)) if english => en,
        Some((zh, _)) => zh,
        None => changes,
    };
    text.trim().chars().take(6000).collect()
}

/// Whether the updater replaces this copy: the NSIS installer only updates the installed one, and
/// a Mac app still in its disk image or a quarantine copy cannot be replaced.
fn is_installed_copy(exe: &Path) -> bool {
    if cfg!(windows) {
        exe.with_file_name("uninstall.exe").is_file()
    } else if cfg!(target_os = "macos") {
        let path = exe.to_string_lossy();
        path.contains(".app/Contents/MacOS/")
            && !path.starts_with("/Volumes/")
            && !path.contains("/AppTranslocation/")
    } else {
        false
    }
}

fn can_install(app: &AppHandle) -> bool {
    let has_key = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|config| config["pubkey"].as_str())
        .is_some_and(|key| !key.is_empty());
    has_key && std::env::current_exe().is_ok_and(|exe| is_installed_copy(&exe))
}

fn parse_release(bytes: &[u8], current: &str) -> Option<Update> {
    let release: Release = serde_json::from_slice(bytes).ok()?;
    let tag = release.tag_name;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(&tag)).ok()?;
    if release.draft || release.prerelease || !version.pre.is_empty() {
        return None;
    }
    Some(Update {
        available: version
            .cmp_precedence(&Version::parse(current).ok()?)
            .is_gt(),
        version: version.to_string(),
        notes: release_notes(&release.body.unwrap_or_default(), is_en()),
        url: format!("https://github.com/Venustar-ZL/StackDock/releases/tag/{tag}"),
        installable: false,
    })
}

async fn fetch_latest() -> AppResult<Update> {
    let offline = |_| {
        AppError::Internal(
            tr(
                "无法连接 GitHub，请检查网络后重试",
                "Cannot reach GitHub. Check your connection and retry.",
            )
            .into(),
        )
    };
    let mut response = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("StackDock")
        .build()
        .map_err(offline)?
        .get(LATEST)
        .send()
        .await
        .map_err(offline)?;
    if matches!(response.status().as_u16(), 403 | 429) {
        return Err(AppError::Internal(
            tr(
                "GitHub 限制请求，请稍后重试",
                "GitHub request limited. Try again later.",
            )
            .into(),
        ));
    }
    let invalid = || {
        AppError::Internal(
            tr(
                "无法获取有效的正式版本信息",
                "No valid stable release information available",
            )
            .into(),
        )
    };
    if !response.status().is_success() {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(offline)? {
        if bytes.len() + chunk.len() > 1024 * 1024 {
            return Err(invalid());
        }
        bytes.extend_from_slice(&chunk);
    }
    parse_release(&bytes, env!("CARGO_PKG_VERSION")).ok_or_else(invalid)
}

async fn check(app: &AppHandle) -> AppResult<Update> {
    let mut update = fetch_latest().await?;
    update.installable = can_install(app);
    let found = update.available.then(|| update.clone());
    let known = available_version(app);
    let new = found.as_ref().map(|update| update.version.clone());
    change(app, |status| {
        // A running installation keeps the release it started with.
        if status.phase == Phase::Idle {
            status.update = found;
            status.error = None;
        }
    });
    if known != new {
        crate::tray::refresh_menu(app);
    }
    Ok(update)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> AppResult<Update> {
    check(&app).await
}

#[tauri::command]
pub fn get_update_status(updates: State<'_, Updates>) -> UpdateStatus {
    updates.lock().clone()
}

#[tauri::command]
pub fn cancel_update(updates: State<'_, Updates>) {
    updates.cancel.notify_waiters();
}

/// Downloads the release, stops every service and restarts into the new version. The outcome is
/// reported through `update-status`, since the window may be reopened meanwhile.
#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppResult<()> {
    let mut busy = false;
    change(&app, |status| {
        busy = status.phase != Phase::Idle;
        if !busy {
            *status = UpdateStatus {
                update: status.update.take(),
                phase: Phase::Downloading,
                ..Default::default()
            };
        }
    });
    if busy {
        return Ok(());
    }
    let error = match run_install(&app, &state).await {
        Ok(()) => None,
        Err(error) => {
            state
                .db
                .record_activity("error", "update", &error.to_string());
            Some(error.to_string())
        }
    };
    change(&app, |status| {
        status.phase = Phase::Idle;
        status.error = error;
    });
    Ok(())
}

fn no_package() -> AppError {
    AppError::NotFound(
        tr(
            "这个版本没有提供自动更新包，请从发布页下载",
            "This release has no automatic update. Download it from the release page.",
        )
        .into(),
    )
}

fn failed(error: tauri_plugin_updater::Error) -> AppError {
    use tauri_plugin_updater::Error::*;
    match error {
        ReleaseNotFound | TargetNotFound(_) | TargetsNotFound(_) => no_package(),
        Minisign(_) | MissingSignedVersion | SignedVersionMismatch { .. } => {
            tracing::error!("rejected update: {error}");
            AppError::BadRequest(
                tr(
                    "下载的安装包没有通过签名校验，未安装。请重试或从发布页下载",
                    "The downloaded package failed signature verification and was not installed. Retry or download it from the release page.",
                )
                .into(),
            )
        }
        e => AppError::Internal(crate::tf!("更新失败：{e}", "Update failed: {e}")),
    }
}

async fn run_install(app: &AppHandle, state: &Arc<AppState>) -> AppResult<()> {
    if !can_install(app) {
        return Err(AppError::BadRequest(
            tr(
                "这个版本不能自动更新，请从发布页下载",
                "This copy cannot update itself. Download the release instead.",
            )
            .into(),
        ));
    }
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(20))
        // The download has no overall limit, so a dead connection must end by itself.
        .configure_client(|client| {
            client
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(30))
        })
        .build()
        .map_err(failed)?;
    let updates = app.state::<Updates>();
    let mut downloaded = 0u64;
    let mut reported = Instant::now();
    let download = async {
        let update = updater
            .check()
            .await
            .map_err(failed)?
            .ok_or_else(no_package)?;
        let bytes = update
            .download(
                |chunk, total| {
                    downloaded += chunk as u64;
                    if reported.elapsed() >= Duration::from_millis(100) {
                        reported = Instant::now();
                        change(app, |status| {
                            status.downloaded = downloaded;
                            status.total = total;
                        });
                    }
                },
                || {},
            )
            .await
            .map_err(failed)?;
        Ok::<_, AppError>((update, bytes))
    };
    let (update, bytes) = tokio::select! {
        result = download => result?,
        _ = updates.cancel.notified() => return Ok(()),
    };

    change(app, |status| status.phase = Phase::Installing);
    state
        .db
        .set_setting(RESTART_KEY, env!("CARGO_PKG_VERSION"))?;
    crate::set_quitting(true);
    let _ = state.processes.stop_all(&state.db).await;
    // On Windows this starts the installer and ends the process.
    let installed = tauri::async_runtime::spawn_blocking(move || update.install(bytes)).await;
    let result = match installed {
        Ok(result) => result.map_err(failed),
        Err(e) => Err(AppError::Internal(e.to_string())),
    };
    if let Err(error) = result {
        crate::set_quitting(false);
        let _ = state.db.set_setting(RESTART_KEY, "");
        return Err(error);
    }
    app.request_restart();
    // Keep showing the installation until the process ends.
    std::future::pending().await
}

/// Whether this launch follows an update. Clears the mark.
pub(crate) fn finish_restart(state: &AppState) -> bool {
    let from = state.db.get_setting(RESTART_KEY, "");
    if from.is_empty() {
        return false;
    }
    let _ = state.db.set_setting(RESTART_KEY, "");
    let to = env!("CARGO_PKG_VERSION");
    if from != to {
        state.db.record_activity(
            "info",
            "update",
            &crate::tf!("已从 v{from} 更新到 v{to}", "Updated from v{from} to v{to}"),
        );
    }
    true
}

/// Checks once a day while the setting is on. Failures stay silent and are retried hourly.
pub(crate) async fn watch(app: AppHandle, state: Arc<AppState>) {
    if cfg!(debug_assertions) {
        return;
    }
    let mut checked: Option<Instant> = None;
    tokio::time::sleep(Duration::from_secs(10)).await;
    loop {
        let due = checked.is_none_or(|at| at.elapsed() >= CHECK_INTERVAL);
        if due && state.db.get_setting("auto_update_check", "true") != "false" {
            match check(&app).await {
                Ok(_) => checked = Some(Instant::now()),
                Err(e) => tracing::info!("update check failed: {e}"),
            }
        }
        tokio::time::sleep(Duration::from_secs(60 * 60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_stable_tags_and_fixed_repository_links() {
        let check = |tag: &str, draft: bool, prerelease: bool| {
            let data = serde_json::json!({"tag_name":tag,"body":"Notes","draft":draft,"prerelease":prerelease,"html_url":"https://example.org/"});
            parse_release(data.to_string().as_bytes(), "0.2.0")
        };
        let update = check("v0.10.0", false, false).unwrap();
        assert!(update.available);
        assert_eq!(
            update.url,
            "https://github.com/Venustar-ZL/StackDock/releases/tag/v0.10.0"
        );
        for tag in ["0.1.9", "v0.2.0", "0.2.0+build"] {
            assert!(!check(tag, false, false).unwrap().available);
        }
        for tag in ["v1.0.0-rc.1", "../other", "v1.0.0?test"] {
            assert!(check(tag, false, false).is_none());
        }
        assert!(check("1.0.0", true, false).is_none());
        assert!(check("1.0.0", false, true).is_none());
    }
    #[test]
    fn notes_follow_the_language_and_leave_out_download_help() {
        let body = "- 修复\n\n### English\n\n- Fixed\n\n<!-- downloads -->\n### Windows";
        assert_eq!(release_notes(body, false), "- 修复");
        assert_eq!(release_notes(body, true), "- Fixed");
        assert_eq!(release_notes("Older release", true), "Older release");
    }

    #[test]
    #[cfg(windows)]
    fn only_the_installed_copy_updates_itself() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("stackdock.exe");
        assert!(!is_installed_copy(&exe));
        std::fs::write(dir.path().join("uninstall.exe"), "").unwrap();
        assert!(is_installed_copy(&exe));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn only_the_installed_copy_updates_itself() {
        let installed = |path: &str| is_installed_copy(Path::new(path));
        assert!(installed(
            "/Applications/StackDock.app/Contents/MacOS/stackdock"
        ));
        assert!(!installed(
            "/Volumes/StackDock/StackDock.app/Contents/MacOS/stackdock"
        ));
        assert!(!installed(
            "/private/var/folders/x/T/AppTranslocation/1/d/StackDock.app/Contents/MacOS/stackdock"
        ));
        assert!(!installed("/src/target/release/stackdock"));
    }
}
