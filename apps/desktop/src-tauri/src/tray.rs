//! Menu bar / system tray icon: the only permanent sign that Phutloei is running.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use crate::controller::Msg;
use crate::settings::RadialAction;
use crate::state::AppState;
use crate::windows;

#[cfg(target_os = "macos")]
const IDLE: Image<'_> = tauri::include_image!("icons/tray-template.png");
#[cfg(not(target_os = "macos"))]
const IDLE: Image<'_> = tauri::include_image!("icons/tray-color.png");
const RECORDING: Image<'_> = tauri::include_image!("icons/tray-recording.png");

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("dictate", "Start or Stop Dictation")?,
            &PredefinedMenuItem::separator(app)?,
            &item("copy", "Copy Last Transcript")?,
            &item("edit", "Edit Last Transcript…")?,
            &item("translate", "Translate Last Transcript…")?,
            &PredefinedMenuItem::separator(app)?,
            &item("settings", "Settings…")?,
            &item("quit", "Quit Phutloei")?,
        ],
    )?;
    TrayIconBuilder::with_id("main")
        .icon_templated(IDLE)
        .tooltip("Phutloei")
        .menu(&menu)
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id().as_ref() {
                "dictate" => state.send(Msg::Shortcut("dictate", true)),
                "copy" => state.send(Msg::Menu(RadialAction::Copy)),
                "edit" => state.send(Msg::Menu(RadialAction::Edit)),
                "translate" => state.send(Msg::Menu(RadialAction::Translate)),
                "settings" => windows::open_settings(app, None),
                "quit" => state.send(Msg::Quit),
                _ => {}
            }
        })
        .build(app)?;
    Ok(())
}

pub fn set_recording(app: &AppHandle, recording: bool) {
    let Some(tray) = app.tray_by_id("main") else { return };
    let _ = if recording { tray.set_icon(Some(RECORDING)) } else { tray.set_icon_templated(Some(IDLE)) };
    let _ = tray.set_tooltip(Some(if recording { "Phutloei is listening" } else { "Phutloei" }));
}
