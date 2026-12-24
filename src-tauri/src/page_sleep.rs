//! Puts the page to sleep while the main window is minimized, so that WebView2 gives memory back.
//! Services, notifications and the tray keep working; the page catches up when it wakes.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{Manager, Window};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Controller, ICoreWebView2_19, ICoreWebView2_3,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use webview2_com::TrySuspendCompletedHandler;
use windows_core::Interface;

use crate::state::AppState;

/// Minimizing for a moment should not cost a wake-up.
const DELAY: Duration = Duration::from_secs(10);

static TURNS: Turns = Turns(AtomicU64::new(0));

/// Counts how often the window was minimized or restored: odd while it is minimized. A sleep
/// that is still pending belongs to one turn and is dropped once the next one has begun.
struct Turns(AtomicU64);

impl Turns {
    /// The new turn, or `None` if the window was only resized.
    fn change(&self, minimized: bool) -> Option<u64> {
        let turn = self.0.load(Ordering::Acquire);
        if minimized == (turn % 2 == 1) {
            return None;
        }
        self.0.store(turn + 1, Ordering::Release);
        Some(turn + 1)
    }

    fn is_current(&self, turn: u64) -> bool {
        self.0.load(Ordering::Acquire) == turn
    }
}

/// Follows a change of the window size, which is how minimizing and restoring are reported.
pub(crate) fn follow(window: &Window) {
    let minimized = window.is_minimized().unwrap_or(false);
    let Some(turn) = TURNS.change(minimized) else {
        return;
    };
    if !minimized {
        set_asleep(window, turn, false);
        return;
    }
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(DELAY).await;
        set_asleep(&window, turn, true);
    });
}

/// A closed window takes its page with it, so the next one starts awake.
pub(crate) fn reset() {
    TURNS.change(false);
}

fn set_asleep(window: &Window, turn: u64, asleep: bool) {
    let Some(page) = window.app_handle().get_webview_window(window.label()) else {
        return;
    };
    let app = window.app_handle().clone();
    // Runs on the main thread, where the turn also changes.
    let _ = page.with_webview(move |webview| {
        if !TURNS.is_current(turn) {
            return;
        }
        app.state::<Arc<AppState>>().processes.pause_logs(asleep);
        if let Err(error) = unsafe { apply(&webview.controller(), asleep) } {
            tracing::debug!(%error, asleep, "the page could not change its sleep state");
        }
    });
}

/// Hiding the page is what allows it to be suspended, and showing it resumes it.
unsafe fn apply(controller: &ICoreWebView2Controller, asleep: bool) -> windows_core::Result<()> {
    controller.SetIsVisible(!asleep)?;
    let webview = controller.CoreWebView2()?;
    // Older runtimes have no memory level but can still be suspended.
    if let Ok(webview) = webview.cast::<ICoreWebView2_19>() {
        webview.SetMemoryUsageTargetLevel(if asleep {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        })?;
    }
    if asleep {
        webview
            .cast::<ICoreWebView2_3>()?
            .TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))?;
    }
    Ok(())
}

#[test]
fn restoring_drops_a_pending_sleep_and_resizing_does_not() {
    let turns = Turns(AtomicU64::new(0));
    assert_eq!(turns.change(false), None);
    let first = turns.change(true).unwrap();
    assert_eq!(turns.change(true), None);
    assert!(turns.is_current(first));

    let restored = turns.change(false).unwrap();
    assert!(!turns.is_current(first));
    assert_eq!(turns.change(false), None);
    assert!(turns.is_current(restored));

    // Minimized again before the first delay has passed: only the new sleep counts.
    let second = turns.change(true).unwrap();
    assert!(!turns.is_current(first));
    assert!(turns.is_current(second));
}
