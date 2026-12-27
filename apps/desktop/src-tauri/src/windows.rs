//! The overlay bar, action menu, transcript panel and settings window.
//!
//! The bar and menu are created once, hidden, and never become the active window.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::controller::{Msg, Overlay};
use crate::geometry::{linear_hit, menu_origin, overlay_origin, radial_hit, Hit, Point, Rect};
use crate::settings::{MenuPlacement, MenuStyle, OverlayPosition, Settings};
use crate::state::{lock, AppState};
use crate::worker::Event;
use crate::{native, shortcuts};

const OVERLAY: &str = "overlay";
const MENU: &str = "menu";
const OVERLAY_HEIGHT: f64 = 150.0;
const LINEAR_WIDTH: f64 = 220.0;
const LINEAR_ROW: f64 = 38.0;

#[cfg(target_os = "macos")]
mod panel {
    use tauri::{AppHandle, LogicalSize, WebviewUrl};
    use tauri_nspanel::{tauri_panel, CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask};

    tauri_panel! {
        panel!(QuietPanel {
            config: {
                can_become_key_window: false,
                can_become_main_window: false,
                is_floating_panel: true
            }
        })
    }

    pub fn create(app: &AppHandle, label: &str, click_through: bool) -> tauri::Result<()> {
        let panel = PanelBuilder::<_, QuietPanel>::new(app, label)
            .url(WebviewUrl::App(format!("{label}.html").into()))
            .level(PanelLevel::Status)
            .size(LogicalSize::new(200.0, 100.0).into())
            .style_mask(StyleMask::empty().borderless().nonactivating_panel())
            .collection_behavior(
                CollectionBehavior::new()
                    .can_join_all_spaces()
                    .stationary()
                    .full_screen_auxiliary()
                    .ignores_cycle(),
            )
            .has_shadow(false)
            .transparent(true)
            .no_activate(true)
            .hides_on_deactivate(false)
            .ignores_mouse_events(click_through)
            .with_window(|w| {
                w.decorations(false)
                    .transparent(true)
                    .visible(false)
                    .accept_first_mouse(true)
                    .skip_taskbar(true)
            })
            .build()?;
        panel.hide();
        Ok(())
    }

    pub fn show(app: &AppHandle, label: &str) {
        if let Ok(panel) = app.get_webview_panel(label) {
            panel.order_front_regardless();
        }
    }

    pub fn hide(app: &AppHandle, label: &str) {
        if let Ok(panel) = app.get_webview_panel(label) {
            panel.hide();
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod panel {
    use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

    pub fn create(app: &AppHandle, label: &str, click_through: bool) -> tauri::Result<()> {
        let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("{label}.html").into()))
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
            .resizable(false)
            .visible(false)
            .build()?;
        window.set_ignore_cursor_events(click_through)
    }

    pub fn show(app: &AppHandle, label: &str) {
        let Some(window) = app.get_webview_window(label) else { return };
        #[cfg(windows)]
        if let Ok(handle) = window.hwnd() {
            return crate::native::show_without_activating(windows::Win32::Foundation::HWND(handle.0));
        }
        let _ = window.show();
    }

    pub fn hide(app: &AppHandle, label: &str) {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.hide();
        }
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    panel::create(app, OVERLAY, true)?;
    panel::create(app, MENU, false)
}

fn on_main(app: &AppHandle, work: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || work(&handle));
}

/// Units per CSS pixel in the native coordinate space at this window's position.
fn place(app: &AppHandle, label: &str, area: Rect, origin: impl Fn(Rect, f64) -> Rect) -> Rect {
    let Some(window) = app.get_webview_window(label) else { return area };
    #[cfg(target_os = "macos")]
    {
        let r = origin(area, 1.0);
        let _ = window.set_size(tauri::LogicalSize::new(r.w, r.h));
        let _ = window.set_position(tauri::LogicalPosition::new(r.x, r.y));
        r
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Moving first lets Windows switch the window to the target monitor's scale.
        let _ = window.set_position(tauri::PhysicalPosition::new(area.x + 1.0, area.y + 1.0));
        let center = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        let monitor = window.monitor_from_point(center.0, center.1).ok().flatten();
        let r = origin(area, monitor.map_or(1.0, |m| m.scale_factor()));
        let _ = window.set_size(tauri::PhysicalSize::new(r.w, r.h));
        let _ = window.set_position(tauri::PhysicalPosition::new(r.x, r.y));
        r
    }
}

// -- overlay --------------------------------------------------------------------------------

static OVERLAY_VISIBLE: Mutex<bool> = Mutex::new(false);

pub fn show_overlay(app: &AppHandle, settings: &Settings, overlay: Overlay) {
    if !settings.appearance.show_overlay {
        return hide_overlay(app);
    }
    let _ = app.emit_to(OVERLAY, "overlay", &overlay);
    if std::mem::replace(&mut *lock(&OVERLAY_VISIBLE), true) {
        return;
    }
    let look = settings.appearance.clone();
    on_main(app, move |app| {
        place(app, OVERLAY, native::work_area(native::cursor()), |area, scale| {
            let (w, h) = (f64::from(look.overlay_width) * scale, OVERLAY_HEIGHT * scale);
            let top = look.overlay_position == OverlayPosition::Top;
            let o = overlay_origin(area, w, h, top, 12.0 * scale);
            Rect { x: o.x, y: o.y, w: w.min(area.w), h }
        });
        if *lock(&OVERLAY_VISIBLE) {
            panel::show(app, OVERLAY);
        }
    });
}

pub fn hide_overlay(app: &AppHandle) {
    if std::mem::replace(&mut *lock(&OVERLAY_VISIBLE), false) {
        let _ = app.emit_to(OVERLAY, "overlay", json!({"status": "hidden", "text": ""}));
        on_main(app, |app| {
            if !*lock(&OVERLAY_VISIBLE) {
                panel::hide(app, OVERLAY);
            }
        });
    }
}

pub fn emit_level(app: &AppHandle, level: f32) {
    if *lock(&OVERLAY_VISIBLE) {
        let _ = app.emit_to(OVERLAY, "level", level);
    }
}

pub fn emit_engine(app: &AppHandle, event: &Event) {
    let payload = match event {
        Event::DownloadProgress { model, done, total } => {
            json!({"kind": "download", "model": model, "done": done, "total": total})
        }
        Event::ModelStatus { model, status } => {
            json!({"kind": "model", "model": model, "status": status})
        }
        _ => return,
    };
    let _ = app.emit_to("settings", "engine", payload);
}

// -- action menu ----------------------------------------------------------------------------

struct Menu {
    rect: Rect,
    style: MenuStyle,
    count: usize,
    selected: Option<usize>,
}

static MENU_STATE: Mutex<Option<Menu>> = Mutex::new(None);
static MENU_GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Serialize)]
struct MenuView {
    visible: bool,
    selected: Option<usize>,
    center: bool,
}

pub fn show_menu(app: &AppHandle, settings: &Settings) {
    let menu = settings.menu.clone();
    if menu.actions.is_empty() {
        return;
    }
    let generation = MENU_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    on_main(app, move |app| {
        let cursor = native::cursor();
        let count = menu.actions.len();
        let rect = place(app, MENU, native::work_area(cursor), |area, scale| {
            let (w, h) = match menu.style {
                MenuStyle::Radial => (f64::from(menu.size), f64::from(menu.size)),
                MenuStyle::Linear => (LINEAR_WIDTH, LINEAR_ROW * count as f64),
            };
            let (w, h) = (w * scale, h * scale);
            let centered = menu.placement == MenuPlacement::Centered;
            let o = menu_origin(area, cursor, w, h, centered, 14.0 * scale);
            Rect { x: o.x, y: o.y, w, h }
        });
        *lock(&MENU_STATE) = Some(Menu { rect, style: menu.style, count, selected: None });
        emit_menu(app, true, None, false);
        panel::show(app, MENU);
        let app = app.clone();
        std::thread::spawn(move || {
            shortcuts::register_menu_keys(&app);
            track_menu(&app, generation, &menu, cursor);
        });
    });
}

/// Follows the pointer while the menu is visible. This works without focus, which a web page
/// in an inactive window cannot do reliably, and it ends together with the menu.
fn track_menu(app: &AppHandle, generation: u64, settings: &crate::settings::Menu, opened: Point) {
    let timeout = Duration::from_millis(settings.timeout_ms.into());
    let mut deadline = Instant::now() + timeout;
    let (mut last, mut was_down, mut moved) = (Hit::Outside, native::mouse_down(), false);
    loop {
        std::thread::sleep(Duration::from_millis(25));
        if MENU_GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        let pointer = native::cursor();
        moved |= (pointer.x - opened.x).hypot(pointer.y - opened.y) > 3.0;
        let hit = match lock(&MENU_STATE).as_ref() {
            None => return,
            // A menu that opened under a resting pointer must still time out.
            Some(_) if !moved => Hit::Outside,
            Some(m) if m.style == MenuStyle::Radial => radial_hit(m.rect, pointer, m.count),
            Some(m) => linear_hit(m.rect, pointer, m.count),
        };
        let down = native::mouse_down();
        if down && !was_down && hit == Hit::Outside {
            return hide_menu(app);
        }
        was_down = down;
        if hit != last {
            last = hit;
            let selected = if let Hit::Item(i) = hit { Some(i) } else { None };
            if let Some(m) = lock(&MENU_STATE).as_mut() {
                m.selected = selected;
            }
            emit_menu(app, true, selected, hit == Hit::Center);
        }
        if hit != Hit::Outside && settings.pause_on_hover {
            deadline = Instant::now() + timeout;
        }
        if Instant::now() >= deadline {
            return hide_menu(app);
        }
    }
}

fn emit_menu(app: &AppHandle, visible: bool, selected: Option<usize>, center: bool) {
    let _ = app.emit_to(MENU, "menu", MenuView { visible, selected, center });
}

pub fn menu_key(app: &AppHandle, action: &str) {
    let selected = {
        let mut state = lock(&MENU_STATE);
        let Some(menu) = state.as_mut() else { return };
        match action {
            "next" => menu.selected = Some(menu.selected.map_or(0, |i| (i + 1) % menu.count)),
            "previous" => {
                menu.selected = Some(menu.selected.map_or(0, |i| (i + menu.count - 1) % menu.count));
            }
            _ => {}
        }
        menu.selected
    };
    match (action, selected) {
        ("dismiss", _) => hide_menu(app),
        ("choose", Some(i)) => choose(app, i),
        _ => emit_menu(app, true, selected, false),
    }
}

pub fn choose(app: &AppHandle, index: usize) {
    let state = app.state::<AppState>();
    if let Some(action) = state.settings().menu.actions.get(index) {
        state.send(Msg::Menu(*action));
    }
}

pub fn hide_menu(app: &AppHandle) {
    if lock(&MENU_STATE).take().is_none() {
        return;
    }
    MENU_GENERATION.fetch_add(1, Ordering::SeqCst);
    emit_menu(app, false, None, false);
    on_main(app, |app| panel::hide(app, MENU));
    let app = app.clone();
    // Unregistering waits for the main thread, so it must not run on it.
    std::thread::spawn(move || shortcuts::release_menu_keys(&app));
}

// -- ordinary windows -----------------------------------------------------------------------

pub fn open_settings(app: &AppHandle, section: Option<&str>) {
    let hash = section.map(|s| format!("#{s}")).unwrap_or_default();
    open(app, "settings", format!("settings.html{hash}"), "Phutloei", (820.0, 600.0), section);
}

pub fn open_panel(app: &AppHandle, mode: &str) {
    open(app, "panel", format!("panel.html#{mode}"), "Phutloei", (520.0, 380.0), Some(mode));
}

fn open(
    app: &AppHandle,
    label: &'static str,
    url: String,
    title: &'static str,
    size: (f64, f64),
    view: Option<&str>,
) {
    let view = view.map(str::to_owned);
    on_main(app, move |app| {
        if let Some(window) = app.get_webview_window(label) {
            if let Some(view) = view {
                let _ = app.emit_to(label, "view", view);
            }
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
            return;
        }
        let built = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
            .title(title)
            .inner_size(size.0, size.1)
            .min_inner_size(420.0, 300.0)
            .center()
            .build();
        match built {
            Ok(window) => drop(window.set_focus()),
            Err(error) => log::error!("window {label}: {error}"),
        }
    });
}

pub fn set_recording(app: &AppHandle, recording: bool) {
    on_main(app, move |app| crate::tray::set_recording(app, recording));
}
