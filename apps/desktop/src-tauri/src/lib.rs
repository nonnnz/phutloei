mod audio;
mod commands;
mod controller;
mod geometry;
mod history;
mod mouse;
mod native;
mod resample;
mod session;
mod settings;
mod shortcuts;
mod sounds;
mod state;
mod tray;
mod windows;
mod worker;

use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::Arc;

use controller::{Controller, Msg};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

struct Paths {
    worker: worker::Launch,
    vocabulary: PathBuf,
}

/// Debug builds run the worker from the source tree; packaged builds use the bundled one.
fn paths(app: &AppHandle, models: PathBuf) -> tauri::Result<Paths> {
    if cfg!(debug_assertions) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let python = if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" };
        return Ok(Paths {
            worker: worker::Launch {
                program: root.join("engines/ai-worker").join(python),
                args: vec!["-m".into(), "phutloei_worker".into()],
                models,
                catalog: root.join("models/manifests/catalog.json"),
            },
            vocabulary: root.join("vocabulary"),
        });
    }
    let resources = app.path().resource_dir()?;
    let program = if cfg!(windows) { "phutloei-worker.exe" } else { "phutloei-worker" };
    Ok(Paths {
        worker: worker::Launch {
            program: resources.join("worker").join(program),
            args: vec![],
            models,
            catalog: resources.join("catalog.json"),
        },
        vocabulary: resources.join("vocabulary"),
    })
}

fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory)?;

    let data_dir = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let settings = settings::Settings::load(&data_dir.join("settings.json"));
    let paths = paths(app, data_dir.join("models"))?;

    let (outbox, inbox) = channel();
    let events = outbox.clone();
    let worker = Arc::new(worker::Worker::new(paths.worker, move |event| {
        let _ = events.send(Msg::Worker(event));
    }));
    app.manage(state::AppState::new(
        data_dir,
        &paths.vocabulary,
        settings.clone(),
        worker.clone(),
        outbox.clone(),
    ));

    windows::create(app)?;
    tray::create(app)?;
    let handle = app.clone();
    std::thread::Builder::new().name("controller".into()).spawn(move || {
        shortcuts::register(&handle, &handle.state::<state::AppState>().settings().shortcuts);
        Controller::new(handle, worker, inbox, outbox).run();
    })?;
    if settings.general.check_updates {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Ok(Some(version)) = commands::update(handle.clone(), false).await {
                let _ = handle.state::<state::AppState>().controller.send(Msg::UpdateAvailable(version));
            }
        });
    }
    if !settings.general.onboarded {
        windows::open_settings(app, Some("setup"));
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,phutloei=info")).init();

    let builder = tauri::Builder::default()
        // Must be first: a second launch only forwards its command and exits.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| match controller::command_line(&args) {
            Some(name) => app.state::<state::AppState>().send(Msg::Shortcut(name, true)),
            None => windows::open_settings(app, None),
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    builder
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_settings,
            commands::shortcut_errors,
            commands::record_shortcut,
            commands::export_settings,
            commands::import_settings,
            commands::reset_settings,
            commands::update,
            commands::vocabulary_packs,
            commands::export_vocabulary,
            commands::import_vocabulary,
            commands::engine,
            commands::microphones,
            commands::monitor_microphone,
            commands::last_session,
            commands::edit_last,
            commands::copy_text,
            commands::paste_text,
            commands::translate,
            commands::enhance,
            commands::confirm_google,
            commands::choose_menu_item,
            commands::history_list,
            commands::delete_local_data,
            commands::set_api_key,
            commands::system,
            commands::request_permission,
        ])
        .setup(|app| setup(app.handle()))
        .build(tauri::generate_context!())
        .expect("Phutloei could not start")
        .run(|app, event| match event {
            // Closing the last window must not quit a tray app.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            RunEvent::WindowEvent { label, event: WindowEvent::Destroyed, .. } if label == "settings" => {
                std::thread::spawn(commands::stop_monitor);
                // The window may have closed while a shortcut was being recorded.
                let settings = app.state::<state::AppState>().settings();
                shortcuts::register(app, &settings.shortcuts);
            }
            RunEvent::Exit => app.state::<state::AppState>().worker.shutdown(),
            _ => {}
        });
}
