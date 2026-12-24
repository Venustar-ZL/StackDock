use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tauri::image::Image;
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
#[cfg(not(target_os = "macos"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
#[cfg(not(target_os = "macos"))]
use tauri::window::Color;
#[cfg(target_os = "macos")]
use tauri::window::{Effect, EffectState, EffectsBuilder};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Theme, WebviewUrl, WebviewWindowBuilder,
};
#[cfg(target_os = "macos")]
use tauri::{LogicalPosition, TitleBarStyle};
use tauri_plugin_opener::OpenerExt;
use tracing::warn;

use crate::i18n::{is_en, tr};
use crate::models::{Service, ServiceRuntimeSnapshot};
use crate::state::AppState;

pub const TRAY_ID: &str = "stackdock-tray";
static RECREATING_MAIN: AtomicBool = AtomicBool::new(false);
/// Menu entries that follow the services without rebuilding a menu that may be open.
static LIVE_ITEMS: Mutex<Option<LiveItems>> = Mutex::new(None);
/// More services than this are grouped by project.
const MAX_FLAT_SERVICES: usize = 12;

struct LiveItems {
    status: MenuItem<tauri::Wry>,
    stop_all: MenuItem<tauri::Wry>,
    shown: (String, bool),
    services: Vec<ServiceItems>,
}

struct ServiceItems {
    id: String,
    label: String,
    expected_port: Option<u16>,
    submenu: Submenu<tauri::Wry>,
    start: MenuItem<tauri::Wry>,
    stop: MenuItem<tauri::Wry>,
    restart: MenuItem<tauri::Wry>,
    open: MenuItem<tauri::Wry>,
    /// Status and whether there is an address to open.
    shown: (String, bool),
}

impl ServiceItems {
    fn new(app: &AppHandle, service: &Service, label: String) -> tauri::Result<Self> {
        let item = |action: &str, text: &str| {
            let id = format!("svc:{action}:{}", service.id);
            MenuItem::with_id(app, id, text, false, None::<&str>)
        };
        let start = item("start", tr("启动", "Start"))?;
        let stop = item("stop", tr("停止", "Stop"))?;
        let restart = item("restart", tr("重启", "Restart"))?;
        let open = item("open", tr("在浏览器中打开", "Open in Browser"))?;
        let submenu = Submenu::with_items(
            app,
            &label,
            true,
            &[
                &start,
                &stop,
                &restart,
                &PredefinedMenuItem::separator(app)?,
                &open,
            ],
        )?;
        Ok(Self {
            id: service.id.clone(),
            label,
            expected_port: service.expected_port,
            submenu,
            start,
            stop,
            restart,
            open,
            shown: Default::default(),
        })
    }

    fn update(&mut self, snapshot: &ServiceRuntimeSnapshot) {
        let shown = (
            snapshot.status.clone(),
            service_url(snapshot, self.expected_port).is_some(),
        );
        if self.shown == shown {
            return;
        }
        let status = shown.0.as_str();
        let note = match status {
            "starting" => tr(" · 启动中", " · Starting"),
            "stopping" => tr(" · 停止中", " · Stopping"),
            "crashed" => tr(" · 异常", " · Crashed"),
            _ => "",
        };
        let active = matches!(status, "running" | "starting");
        let _ = self.submenu.set_text(format!("{}{note}", self.label));
        let _ = self.submenu.set_icon(Some(status_dot(status)));
        let _ = self.start.set_enabled(!active && status != "stopping");
        let _ = self.stop.set_enabled(active);
        let _ = self.restart.set_enabled(active);
        let _ = self.open.set_enabled(shown.1);
        self.shown = shown;
    }
}

/// The address the service page shows: a logged one, or the expected port once it is open.
fn service_url(snapshot: &ServiceRuntimeSnapshot, expected_port: Option<u16>) -> Option<String> {
    if snapshot.status != "running" {
        return None;
    }
    if let Some(url) = snapshot.detected_urls.first() {
        return (url.starts_with("http://") || url.starts_with("https://")).then(|| url.clone());
    }
    snapshot.ready_at.as_ref()?;
    let port = snapshot
        .actual_port
        .or(snapshot.launch_port)
        .or(expected_port);
    port.map(|port| format!("http://localhost:{port}"))
}

fn status_dot(status: &str) -> Image<'static> {
    let rgb = match status {
        "running" => [34, 181, 115],
        "starting" | "stopping" => [230, 150, 30],
        "crashed" => [226, 65, 60],
        _ => [150, 155, 165],
    };
    // Windows draws menu bitmaps at 16 px whatever the display scale; macOS fits 36 px into 18 pt.
    #[cfg(windows)]
    let (size, diameter) = {
        let small_icon = small_icon_size();
        (16u32, (small_icon as f32 / 2.0).clamp(8.0, 14.0))
    };
    #[cfg(not(windows))]
    let (size, diameter) = (36u32, 16.0f32);
    let centre = size as f32 / 2.0;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let distance = (x as f32 + 0.5 - centre).hypot(y as f32 + 0.5 - centre);
            let alpha = (diameter / 2.0 - distance + 0.5).clamp(0.0, 1.0);
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], (alpha * 255.0) as u8]);
        }
    }
    Image::new_owned(rgba, size, size)
}

/// The tray icon size for the system's display scale.
#[cfg(windows)]
fn small_icon_size() -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
    u32::try_from(unsafe { GetSystemMetrics(SM_CXSMICON) })
        .ok()
        .filter(|size| *size > 0)
        .unwrap_or(16)
}

/// Menu text; Windows would read a single `&` as a shortcut marker.
fn menu_label(text: String) -> String {
    if cfg!(windows) {
        text.replace('&', "&&")
    } else {
        text
    }
}

struct RecreateGuard;

impl Drop for RecreateGuard {
    fn drop(&mut self) {
        RECREATING_MAIN.store(false, Ordering::Release);
    }
}

fn status_line(running: i64, total: i64, crashed: i64) -> String {
    let mut line = match (running, is_en()) {
        (0, true) => "No services running".to_owned(),
        (0, false) => "没有正在运行的服务".to_owned(),
        (_, true) => format!("{running} of {total} services running"),
        (_, false) => format!("{running} / {total} 个服务运行中"),
    };
    if crashed > 0 {
        line += &if is_en() {
            format!(" · {crashed} crashed")
        } else {
            format!(" · {crashed} 个异常")
        };
    }
    line
}

/// The status line and whether there is anything to stop.
fn live_state(state: &AppState, total: i64) -> (String, bool) {
    let (running, crashed) = state.processes.running_and_crashed_counts();
    (status_line(running, total, crashed), running > 0)
}

fn refresh_live_items(app: &AppHandle, total: i64) {
    let handle = app.clone();
    // Counting and updating both happen on the main thread, so the last update shown is the newest.
    let _ = app.run_on_main_thread(move || {
        let state = handle.state::<Arc<AppState>>();
        let shown = live_state(&state, total);
        let mut live = LIVE_ITEMS.lock().unwrap_or_else(|p| p.into_inner());
        let Some(items) = live.as_mut() else {
            return;
        };
        if items.shown != shown {
            let _ = items.status.set_text(&shown.0);
            let _ = items.stop_all.set_enabled(shown.1);
            items.shown = shown;
        }
        for service in &mut items.services {
            service.update(&state.processes.get_snapshot(&service.id));
        }
    });
}

fn menu(app: &AppHandle, state: &AppState) -> tauri::Result<Menu<tauri::Wry>> {
    let total = state.db.count_summary().map_or(0, |counts| counts.1);
    let shown = live_state(state, total);
    let status_item = MenuItem::with_id(app, "status", &shown.0, false, None::<&str>)?;
    let show_item = MenuItem::with_id(
        app,
        "show",
        tr("打开主窗口", "Show StackDock"),
        true,
        None::<&str>,
    )?;
    let stop_all_item = MenuItem::with_id(
        app,
        "stop_all",
        tr("停止全部服务", "Stop All Services"),
        shown.1,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(
        app,
        "quit",
        tr("退出并停止所有进程", "Quit & Stop All Processes"),
        true,
        None::<&str>,
    )?;

    let separator = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &separator()?,
            &show_item,
            &stop_all_item,
            &separator()?,
        ],
    )?;

    if let Some(version) = crate::updates::available_version(app) {
        let text = crate::tf!("更新到 v{version}…", "Update to v{version}…");
        menu.insert(
            &MenuItem::with_id(app, "update", text, true, None::<&str>)?,
            2,
        )?;
    }

    let projects = state.db.list_projects().unwrap_or_default();
    let mut services = Vec::new();
    let mut sets = Vec::new();
    let grouped = usize::try_from(total).unwrap_or(0) > MAX_FLAT_SERVICES;
    for project in &projects {
        let first = services.len();
        for service in state
            .db
            .list_services(Some(&project.id))
            .unwrap_or_default()
        {
            let label = if grouped || projects.len() == 1 {
                service.name.clone()
            } else {
                format!("{} / {}", project.name, service.name)
            };
            let mut items = ServiceItems::new(app, &service, menu_label(label))?;
            items.update(&state.processes.get_snapshot(&service.id));
            services.push(items);
        }
        let entries: Vec<&dyn IsMenuItem<tauri::Wry>> = services[first..]
            .iter()
            .map(|items| &items.submenu as _)
            .collect();
        if grouped && !entries.is_empty() {
            let name = menu_label(project.name.clone());
            menu.append(&Submenu::with_items(app, name, true, &entries)?)?;
        } else {
            menu.append_items(&entries)?;
        }

        let Ok(flow) = crate::workflow::Workflow::load(&state.db, &project.id) else {
            continue;
        };
        for name in flow.sets.keys() {
            let id = format!("set:{}:{name}", project.id);
            let prefix = tr("启动", "Start");
            let text = menu_label(format!("{prefix} · {} / {name}", project.name));
            sets.push(MenuItem::with_id(app, id, text, true, None::<&str>)?);
        }
    }
    if !services.is_empty() {
        menu.append(&separator()?)?;
    }
    if !sets.is_empty() {
        for set in &sets {
            menu.append(set)?;
        }
        menu.append(&separator()?)?;
    }
    menu.append(&quit_item)?;
    let live = LiveItems {
        status: status_item,
        stop_all: stop_all_item,
        shown,
        services,
    };
    // Bound to a name so the old items are dropped after the lock is released.
    let _old = LIVE_ITEMS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .replace(live);
    Ok(menu)
}

pub fn refresh_menu(app: &AppHandle) {
    let handle = app.clone();
    // On the main thread, so two changes at once cannot leave an older menu in the tray.
    let _ = app.run_on_main_thread(move || {
        let state = handle.state::<Arc<AppState>>();
        if let Some(tray) = handle.tray_by_id(TRAY_ID) {
            if let Ok(new_menu) = menu(&handle, &state) {
                let _ = tray.set_menu(Some(new_menu));
            }
        }
        // Catches a service that changed while the menu was being built.
        refresh_tray_tooltip(&handle, &state);
        #[cfg(target_os = "macos")]
        refresh_macos_app_menu(&handle);
    });
}

#[cfg(target_os = "macos")]
pub fn build_macos_app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let app_quit = MenuItem::with_id(
        app,
        "app_quit",
        tr("退出 StackDock", "Quit StackDock"),
        true,
        Some("CmdOrCtrl+Q"),
    )?;
    let app_menu = Submenu::with_items(
        app,
        "StackDock",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &app_quit,
        ],
    )?;
    let edit_menu = Submenu::with_items(
        app,
        tr("编辑", "Edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let window_menu = Submenu::with_items(
        app,
        tr("窗口", "Window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit_menu, &window_menu])
}

#[cfg(target_os = "macos")]
pub fn refresh_macos_app_menu(app: &AppHandle) {
    if let Ok(m) = build_macos_app_menu(app) {
        let _ = app.set_menu(m);
    }
}

#[cfg(windows)]
fn tray_icon(app: &AppHandle) -> Option<Image<'static>> {
    // The window icon is the large one; the tray has its own drawing for each small size.
    Image::from_app_icon_resource(small_icon_size())
        .ok()
        .or_else(|| {
            app.default_window_icon()
                .map(|icon| icon.clone().to_owned())
        })
}

#[cfg(not(windows))]
fn tray_icon(app: &AppHandle) -> Option<Image<'static>> {
    app.default_window_icon()
        .map(|icon| icon.clone().to_owned())
}

fn run_service_action(app: &AppHandle, state: &Arc<AppState>, action: &str, id: &str) {
    let fail = |state: &AppState, error: String| {
        state.db.record_activity("error", "tray", &error);
        state.emit("project-start-failed", json!(error));
    };
    if action == "open" {
        let port = state.db.get_service(id).ok().flatten();
        let port = port.and_then(|service| service.expected_port);
        if let Some(url) = service_url(&state.processes.get_snapshot(id), port) {
            if let Err(e) = app.opener().open_url(url, None::<&str>) {
                fail(state, e.to_string());
            }
        }
        return;
    }
    let (state, action, id) = (state.clone(), action.to_owned(), id.to_owned());
    tauri::async_runtime::spawn(async move {
        let (processes, db) = (&state.processes, &state.db);
        let result = match action.as_str() {
            "start" => processes.start_service(db, &state.secrets, &id).await,
            "restart" => processes.restart_service(db, &state.secrets, &id).await,
            _ => processes.stop_service(db, &id).await,
        };
        if let Err(e) = result {
            fail(&state, e.to_string());
        }
    });
}

pub fn setup_tray(app: &AppHandle, state: Arc<AppState>) -> tauri::Result<()> {
    let menu = menu(app, &state)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("StackDock")
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event({
            let st = state.clone();
            move |app_handle, event| match event.id.as_ref() {
                // The window shows the update in its top bar.
                "show" | "update" => reveal_main_window(app_handle),
                id if id.starts_with("set:") => {
                    let Some((project, name)) = id[4..].split_once(':') else {
                        return;
                    };
                    let (project, name, state) = (project.to_owned(), name.to_owned(), st.clone());
                    tauri::async_runtime::spawn(async move {
                        if let Err(e) =
                            crate::workflow_commands::execute(&state, &project, (&name, "start"))
                                .await
                        {
                            state.db.record_activity("error", "tray", &e.to_string());
                            state.emit("project-start-failed", json!(e.to_string()));
                        }
                    });
                }
                id if id.starts_with("svc:") => {
                    if let Some((action, service)) = id[4..].split_once(':') {
                        run_service_action(app_handle, &st, action, service);
                    }
                }
                "stop_all" => {
                    let st_c = st.clone();
                    let app_c = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = st_c.processes.stop_all(&st_c.db).await;
                        st_c.db.record_activity(
                            "warn",
                            "tray",
                            tr(
                                "通过系统托盘停止全部服务",
                                "Stopped all services from system tray",
                            ),
                        );
                        refresh_tray_tooltip(&app_c, &st_c);
                        st_c.emit("state-changed", json!({ "kind": "tray_stop_all" }));
                    });
                }
                "quit" => {
                    let intercepted = app_handle.get_webview_window("main").is_some_and(|win| {
                        crate::config_guard::intercept(&win.as_ref().window(), true)
                    });
                    if !intercepted {
                        crate::quit_gracefully(app_handle, &st);
                    }
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            #[cfg(not(target_os = "macos"))]
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                reveal_main_window(tray.app_handle());
            }
            #[cfg(target_os = "macos")]
            let _ = (tray, event);
        });

    if cfg!(target_os = "macos") {
        // A template image: macOS colours it to match the menu bar, like every other item there.
        builder = builder.icon_templated(tauri::include_image!("icons/macos/tray.png"));
    } else if let Some(icon) = tray_icon(app) {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    refresh_tray_tooltip(app, &state);
    Ok(())
}

pub fn sync_window_theme(app: &AppHandle, theme: &str) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let chosen = window_theme(theme);
    let _ = win.set_theme(chosen);
    let shown = chosen.unwrap_or_else(|| win.theme().unwrap_or(Theme::Dark));
    sync_window_background(app, shown);
}

/// The fixed window theme for a saved setting; `None` follows the system.
fn window_theme(setting: &str) -> Option<Theme> {
    match setting {
        "light" => Some(Theme::Light),
        "auto" => None,
        _ => Some(Theme::Dark),
    }
}

#[cfg(not(target_os = "macos"))]
fn background_for(theme: Theme) -> Color {
    if theme == Theme::Light {
        Color(234, 235, 238, 255)
    } else {
        Color(9, 10, 12, 255)
    }
}

/// Matches the native background behind the page, seen while it loads or the window resizes.
pub fn sync_window_background(app: &AppHandle, theme: Theme) {
    #[cfg(not(target_os = "macos"))]
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_background_color(Some(background_for(theme)));
    }
    #[cfg(target_os = "macos")]
    let _ = (app, theme);
}

pub(crate) fn create_main_window(
    app: &AppHandle,
    apply_saved_bounds: bool,
) -> tauri::Result<tauri::WebviewWindow> {
    let theme_setting = app.state::<Arc<AppState>>().db.get_setting("theme", "dark");
    let chosen_theme = window_theme(&theme_setting);

    let builder = if let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main") {
        WebviewWindowBuilder::from_config(app, cfg)?
    } else {
        WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
            .title("StackDock")
            .inner_size(1140.0, 740.0)
            .min_inner_size(880.0, 580.0)
            .decorations(false)
            .resizable(true)
            .center()
    };

    #[cfg(target_os = "macos")]
    let builder = builder
        .decorations(true)
        .hidden_title(true)
        .transparent(true)
        .theme(chosen_theme)
        .title_bar_style(TitleBarStyle::Overlay)
        .traffic_light_position(LogicalPosition::new(18.0, 27.0))
        .effects(
            EffectsBuilder::new()
                .effect(Effect::Sidebar)
                .state(EffectState::FollowsWindowActiveState)
                .build(),
        );

    #[cfg(not(target_os = "macos"))]
    let builder = builder
        .theme(chosen_theme)
        .background_color(background_for(chosen_theme.unwrap_or(Theme::Dark)));

    let win = builder.visible(false).build()?;
    if chosen_theme.is_none() {
        // The system theme is only known once the window exists; it is still hidden here.
        sync_window_background(app, win.theme().unwrap_or(Theme::Dark));
    }
    if crate::is_quitting() {
        let _ = win.hide();
        return Ok(win);
    }

    if apply_saved_bounds {
        if let Some(bounds) = crate::saved_main_bounds() {
            if !bounds.maximized {
                let _ = win.set_size(PhysicalSize::new(bounds.width, bounds.height));
                if is_position_on_any_monitor(&win, bounds.x, bounds.y, bounds.width, bounds.height)
                {
                    let _ = win.set_position(PhysicalPosition::new(bounds.x, bounds.y));
                }
            }
            let _ = win.show();
            if bounds.maximized {
                let _ = win.maximize();
            }
        } else {
            let _ = win.show();
        }
    } else {
        let _ = win.show();
    }

    app.state::<Arc<AppState>>().processes.pause_logs(false);
    #[cfg(target_os = "macos")]
    let _ = app.show();
    let _ = win.set_focus();
    Ok(win)
}

pub fn reveal_main_window(app: &AppHandle) {
    if crate::is_quitting() {
        return;
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        app.state::<Arc<AppState>>().processes.pause_logs(false);
        #[cfg(target_os = "macos")]
        let _ = app.show();
        let _ = win.set_focus();
        return;
    }

    if RECREATING_MAIN.swap(true, Ordering::AcqRel) {
        return;
    }

    // Spawn off the Win32 event loop thread: calling WebviewWindowBuilder::build synchronously
    // inside a tray or single-instance callback can deadlock WebView2 initialization on Windows.
    let app_handle = app.clone();
    std::thread::spawn(move || {
        let _guard = RecreateGuard;
        if crate::is_quitting() {
            return;
        }
        if let Some(win) = app_handle.get_webview_window("main") {
            let _ = win.unminimize();
            let _ = win.show();
            app_handle
                .state::<Arc<AppState>>()
                .processes
                .pause_logs(false);
            #[cfg(target_os = "macos")]
            let _ = app_handle.show();
            let _ = win.set_focus();
            return;
        }

        if let Err(err) = create_main_window(&app_handle, true) {
            warn!("failed to recreate main window from tray: {err}");
        }
    });
}

fn rect_has_visible_overlap(win: (i32, i32, u32, u32), monitor: (i32, i32, u32, u32)) -> bool {
    let (x, y, width, height) = win;
    let (mon_x, mon_y, mon_w, mon_h) = monitor;
    let left = i64::from(x);
    let top = i64::from(y);
    let right = left.saturating_add(i64::from(width));
    let bottom = top.saturating_add(i64::from(height));

    let m_left = i64::from(mon_x);
    let m_top = i64::from(mon_y);
    let m_right = m_left.saturating_add(i64::from(mon_w));
    let m_bottom = m_top.saturating_add(i64::from(mon_h));

    // Require at least 100px horizontal and 60px vertical overlap so titlebar stays reachable.
    (right.min(m_right) - left.max(m_left)) >= 100 && (bottom.min(m_bottom) - top.max(m_top)) >= 60
}

fn is_position_on_any_monitor(
    win: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> bool {
    let Ok(monitors) = win.available_monitors() else {
        return true;
    };
    if monitors.is_empty() {
        return true;
    }
    monitors.into_iter().any(|m| {
        let mp = m.position();
        let ms = m.size();
        rect_has_visible_overlap((x, y, width, height), (mp.x, mp.y, ms.width, ms.height))
    })
}

pub fn refresh_tray_tooltip(app: &AppHandle, state: &AppState) {
    let (total_projects, total_services, total_jdks, _, _) =
        state.db.count_summary().unwrap_or((0, 0, 0, 0, 0));
    let (running, crashed) = state.processes.running_and_crashed_counts();
    let text = if is_en() {
        if crashed > 0 {
            format!(
                "StackDock\nRunning: {running} / {total_services} ({crashed} crashed) | Projects: {total_projects} | JDKs: {total_jdks}"
            )
        } else {
            format!(
                "StackDock\nRunning: {running} / {total_services} | Projects: {total_projects} | JDKs: {total_jdks}"
            )
        }
    } else if crashed > 0 {
        format!(
            "StackDock\n运行中：{running} / {total_services}（异常 {crashed}） | 项目：{total_projects} | JDK：{total_jdks}"
        )
    } else {
        format!(
            "StackDock\n运行中：{running} / {total_services} | 项目：{total_projects} | JDK：{total_jdks}"
        )
    };
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(text));
    }
    refresh_live_items(app, total_services);
}

#[cfg(test)]
mod tests {
    use super::{rect_has_visible_overlap, service_url, status_line};
    use crate::models::ServiceRuntimeSnapshot;

    #[test]
    fn menu_opens_only_the_web_address_of_a_running_service() {
        let mut snap = ServiceRuntimeSnapshot::stopped("a");
        snap.ready_at = Some("now".into());
        assert_eq!(service_url(&snap, Some(8080)), None);
        snap.status = "running".into();
        assert_eq!(
            service_url(&snap, Some(8080)).as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(service_url(&snap, None), None);
        snap.detected_urls = vec!["http://localhost:5173/".into()];
        assert_eq!(
            service_url(&snap, Some(8080)).as_deref(),
            Some("http://localhost:5173/")
        );
        // The address comes from the service's own output, so never hand anything else to the OS.
        snap.detected_urls = vec!["file:///C:/Windows/System32/calc.exe".into()];
        assert_eq!(service_url(&snap, Some(8080)), None);
    }

    #[test]
    fn menu_status_line_reports_running_and_crashed_services() {
        // The locale is process-wide and other tests change it, so accept either language.
        let one_of = |line: String, zh: &str, en: &str| assert!(line == zh || line == en, "{line}");
        one_of(
            status_line(0, 4, 0),
            "没有正在运行的服务",
            "No services running",
        );
        one_of(
            status_line(3, 8, 0),
            "3 / 8 个服务运行中",
            "3 of 8 services running",
        );
        one_of(
            status_line(3, 8, 1),
            "3 / 8 个服务运行中 · 1 个异常",
            "3 of 8 services running · 1 crashed",
        );
    }

    #[test]
    fn monitor_overlap_handles_negative_and_extreme_coordinates_without_overflow() {
        // Window on a secondary monitor located to the left of the primary display.
        assert!(rect_has_visible_overlap(
            (-1600, 100, 1140, 740),
            (-1920, 0, 1920, 1080)
        ));
        // Completely off-screen extreme negative coordinates must not underflow i32.
        assert!(!rect_has_visible_overlap(
            (i32::MIN, i32::MIN, 1140, 740),
            (0, 0, 1920, 1080)
        ));
        // Barely overlapping (< 100px wide) is rejected so titlebar stays reachable.
        assert!(!rect_has_visible_overlap(
            (1850, 100, 1140, 740),
            (0, 0, 1920, 1080)
        ));
    }
}
