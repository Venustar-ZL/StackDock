//! Lets the page of the main window give memory back while nobody uses it. Behind another program
//! it keeps running with a smaller memory target; minimized, it sleeps until it is restored.
//! Services, notifications and the tray are not affected.
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::{Manager, Window};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Controller, ICoreWebView2_19, ICoreWebView2_3,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use webview2_com::TrySuspendCompletedHandler;
use windows_core::Interface;
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::state::AppState;

/// Looking away for a moment should not cost anything.
const DELAY: Duration = Duration::from_secs(10);

static USAGE: Mutex<Usage> = Mutex::new(Usage::new());

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    InUse,
    Behind,
    Minimized,
}

/// What the window reported last. `turn` counts the changes, so that a rest that is still pending
/// can tell that it is outdated.
struct Usage {
    minimized: bool,
    focused: bool,
    turn: u64,
}

impl Usage {
    const fn new() -> Self {
        Self {
            minimized: false,
            focused: true,
            turn: 0,
        }
    }

    fn page(&self) -> Page {
        match (self.minimized, self.focused) {
            (true, _) => Page::Minimized,
            (false, true) => Page::InUse,
            (false, false) => Page::Behind,
        }
    }

    /// The page before and after the report, or `None` if it stays the same.
    fn report(&mut self, minimized: bool, focused: bool) -> Option<(Page, Page)> {
        let before = self.page();
        (self.minimized, self.focused) = (minimized, focused);
        let after = self.page();
        if before == after {
            return None;
        }
        self.turn += 1;
        Some((before, after))
    }

    /// A rest belongs to the change it followed. Waking only depends on the window being visible,
    /// so that a change of focus right after restoring cannot leave the page hidden.
    fn allows(&self, to: Page, turn: u64) -> bool {
        match to {
            Page::InUse => !self.minimized,
            _ => self.turn == turn,
        }
    }
}

fn usage() -> std::sync::MutexGuard<'static, Usage> {
    USAGE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Minimizing and restoring are reported as a change of the size.
pub(crate) fn resized(window: &Window) {
    let minimized = window.is_minimized().unwrap_or(false);
    let focused = usage().focused;
    follow(window, minimized, focused);
}

pub(crate) fn focused(window: &Window, focused: bool) {
    let minimized = usage().minimized;
    follow(window, minimized, focused);
}

/// A closed window takes its page with it, so the next one starts in use.
pub(crate) fn reset() {
    let _ = usage().report(false, true);
}

fn follow(window: &Window, minimized: bool, focused: bool) {
    let (before, after, turn) = {
        let mut usage = usage();
        let Some((before, after)) = usage.report(minimized, focused) else {
            return;
        };
        (before, after, usage.turn)
    };
    // A restored window is seen at once, even if another one has the focus.
    if after == Page::InUse || before == Page::Minimized {
        set(window, Page::InUse, turn);
    }
    if after != Page::InUse {
        let window = window.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(DELAY).await;
            set(&window, after, turn);
        });
    }
}

fn set(window: &Window, to: Page, turn: u64) {
    let Some(page) = window.app_handle().get_webview_window(window.label()) else {
        return;
    };
    let window = window.clone();
    // Runs on the main thread, where the reports also arrive.
    let _ = page.with_webview(move |webview| {
        if !usage().allows(to, turn) || (to == Page::Behind && is_foreground(&window)) {
            return;
        }
        let processes = &window.state::<Arc<AppState>>().processes;
        if to != Page::Behind {
            processes.pause_logs(to == Page::Minimized);
        }
        if let Err(error) = unsafe { apply(&webview.controller(), to) } {
            tracing::debug!(%error, ?to, "the page could not change how it rests");
        }
    });
}

/// The page can lose the focus to another part of its own window.
fn is_foreground(window: &Window) -> bool {
    let foreground = unsafe { GetForegroundWindow() };
    window.hwnd().is_ok_and(|hwnd| hwnd.0 == foreground)
}

unsafe fn apply(controller: &ICoreWebView2Controller, to: Page) -> windows_core::Result<()> {
    // Hiding the page is what allows it to be suspended, and showing it resumes it.
    controller.SetIsVisible(to != Page::Minimized)?;
    let webview = controller.CoreWebView2()?;
    // Older runtimes have no memory target but can still be suspended.
    if let Ok(webview) = webview.cast::<ICoreWebView2_19>() {
        webview.SetMemoryUsageTargetLevel(if to == Page::InUse {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        })?;
    }
    if to == Page::Minimized {
        webview
            .cast::<ICoreWebView2_3>()?
            .TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))?;
    }
    Ok(())
}

#[test]
fn every_change_outdates_a_pending_rest_and_repeats_do_not() {
    use Page::*;
    let mut usage = Usage::new();
    assert_eq!(usage.report(false, true), None);
    assert_eq!(usage.report(false, false), Some((InUse, Behind)));
    let behind = usage.turn;
    // Resizing a window that is behind another one changes nothing.
    assert_eq!(usage.report(false, false), None);
    assert_eq!(usage.turn, behind);

    assert_eq!(usage.report(true, false), Some((Behind, Minimized)));
    // The focus does not matter while it is minimized.
    assert_eq!(usage.report(true, true), None);
    let minimized = usage.turn;
    assert!(minimized > behind);

    // Restored without the focus, then clicked.
    assert_eq!(usage.report(true, false), None);
    assert_eq!(usage.report(false, false), Some((Minimized, Behind)));
    assert_eq!(usage.report(false, true), Some((Behind, InUse)));
    assert_eq!(usage.turn, minimized + 2);
    assert!(!usage.allows(Minimized, minimized));

    // The focus moves on while a restored page is about to wake.
    usage.report(true, true);
    usage.report(false, true);
    let restored = usage.turn;
    usage.report(false, false);
    assert!(usage.allows(InUse, restored));
    assert!(!usage.allows(Behind, restored));
    usage.report(true, false);
    assert!(!usage.allows(InUse, restored));
}
