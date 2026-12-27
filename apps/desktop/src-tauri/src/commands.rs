//! The complete interface available to Phutloei's own windows.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

use crate::audio::{self, Recorder};
use crate::controller::{copy, value_text, Msg};
use crate::settings::{Settings, TranslationProvider};
use crate::state::{lock, AppState, LastSession};
use crate::{history, native, shortcuts, windows};

type Result<T> = std::result::Result<T, String>;

const KEY_SERVICE: &str = "app.phutloei.desktop";
const KEY_NAME: &str = "remote-api-key";

fn text<E: ToString>(error: E) -> String {
    error.to_string()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command(async)]
pub fn set_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings> {
    apply(&app, &state, settings)
}

fn apply(app: &AppHandle, state: &AppState, new: Settings) -> Result<Settings> {
    let old = state.settings();
    let saved = state.update(|s| *s = new)?;
    if old.shortcuts != saved.shortcuts {
        shortcuts::register(app, &saved.shortcuts);
    }
    if old.general.start_at_login != saved.general.start_at_login {
        let autostart = app.autolaunch();
        let result = if saved.general.start_at_login { autostart.enable() } else { autostart.disable() };
        result.map_err(text)?;
    }
    if (&old.audio, &old.engine, &old.text) != (&saved.audio, &saved.engine, &saved.text) {
        state.send(Msg::SettingsChanged);
    }
    app.emit("settings", &saved).map_err(text)?;
    Ok(saved)
}

#[tauri::command]
pub fn shortcut_errors(state: State<'_, AppState>) -> BTreeMap<String, String> {
    lock(&state.shortcut_errors).clone()
}

/// Pauses all shortcuts while a new one is recorded in Settings.
#[tauri::command(async)]
pub fn record_shortcut(app: AppHandle, state: State<'_, AppState>, on: bool) {
    if on {
        shortcuts::pause(&app);
    } else {
        shortcuts::register(&app, &state.settings().shortcuts);
    }
}

#[tauri::command(async)]
pub fn export_settings(state: State<'_, AppState>, path: PathBuf) -> Result<()> {
    state.settings().save(&path).map_err(text)
}

#[tauri::command(async)]
pub fn import_settings(app: AppHandle, state: State<'_, AppState>, path: PathBuf) -> Result<Settings> {
    let content = std::fs::read_to_string(path).map_err(text)?;
    let mut settings = Settings::parse(&content).map_err(text)?;
    // Consent belongs to this computer and is never imported.
    let current = state.settings();
    settings.privacy = current.privacy;
    settings.general.onboarded = current.general.onboarded;
    apply(&app, &state, settings)
}

#[tauri::command(async)]
pub fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> Result<Settings> {
    let mut settings = Settings::default();
    settings.general.onboarded = true;
    apply(&app, &state, settings)
}

/// The key that release builds are signed with. Builds without one cannot update themselves.
const UPDATE_KEY: Option<&str> = option_env!("PHUTLOEI_UPDATER_PUBKEY");
const UPDATE_URL: &str = "https://github.com/nonnnz/phutloei/releases/latest/download/latest.json";

/// Returns the newer version, if any. The updater verifies the signature before installing.
#[tauri::command]
pub async fn update(app: AppHandle, install: bool) -> Result<Option<String>> {
    use tauri_plugin_updater::UpdaterExt;
    let key = UPDATE_KEY.filter(|k| !k.is_empty()).ok_or("This build cannot update itself")?;
    let endpoint = url::Url::parse(UPDATE_URL).map_err(text)?;
    // On Windows the installer starts from inside `install` and this process ends there.
    let closing = app.clone();
    let builder = app
        .updater_builder()
        .on_before_exit(move || closing.state::<AppState>().worker.shutdown())
        .pubkey(key)
        .endpoints(vec![endpoint])
        .map_err(text)?;
    let Some(update) = builder.build().map_err(text)?.check().await.map_err(text)? else {
        return Ok(None);
    };
    if install {
        update.download_and_install(|_, _| {}, || {}).await.map_err(text)?;
        app.state::<AppState>().worker.shutdown();
        app.restart();
    }
    Ok(Some(update.version))
}

#[derive(Serialize)]
pub struct Pack {
    id: String,
    name: String,
    entries: usize,
}

#[tauri::command]
pub fn vocabulary_packs(state: State<'_, AppState>) -> Vec<Pack> {
    state.packs().into_iter().map(|(id, name, entries)| Pack { id, name, entries }).collect()
}

#[tauri::command(async)]
pub fn export_vocabulary(state: State<'_, AppState>, path: PathBuf) -> Result<()> {
    let data = serde_json::to_vec_pretty(&state.settings().text.personal).map_err(text)?;
    std::fs::write(path, data).map_err(text)
}

#[tauri::command(async)]
pub fn import_vocabulary(app: AppHandle, state: State<'_, AppState>, path: PathBuf) -> Result<Settings> {
    let data = std::fs::read(path).map_err(text)?;
    let entries: BTreeMap<String, String> =
        serde_json::from_slice(&data).map_err(|_| "Expected a JSON object of spoken: written pairs")?;
    let mut settings = state.settings();
    settings.text.personal.extend(entries);
    apply(&app, &state, settings)
}

// -- engine ---------------------------------------------------------------------------------

/// Requests from Settings that map directly to the worker. Everything else is refused.
#[tauri::command(async)]
pub fn engine(
    state: State<'_, AppState>,
    request: String,
    model: Option<String>,
    path: Option<String>,
) -> Result<Value> {
    let message = match (request.as_str(), model, path) {
        ("models.list" | "diagnostics" | "load" | "unload", _, _) => json!({"type": request}),
        ("models.download" | "models.cancel" | "models.remove" | "models.verify", Some(model), _) => {
            json!({"type": request, "model": model})
        }
        ("models.import", _, Some(path)) => json!({"type": request, "path": path}),
        _ => return Err("unsupported request".into()),
    };
    state.worker.call(message)
}

#[tauri::command(async)]
pub fn microphones() -> Vec<audio::Microphone> {
    audio::microphones()
}

static MONITOR: Mutex<Option<Recorder>> = Mutex::new(None);

/// Input meter in Settings. The sound is measured and dropped, never sent to the engine.
#[tauri::command(async)]
pub fn monitor_microphone(app: AppHandle, state: State<'_, AppState>, on: bool) -> Result<()> {
    let mut monitor = lock(&MONITOR);
    *monitor = None;
    if on {
        let device = state.settings().audio.device;
        let emit = move |p: audio::Packet| drop(app.emit_to("settings", "level", p.level));
        *monitor = Some(Recorder::start(&device, emit, |_| {})?);
    }
    Ok(())
}

pub fn stop_monitor() {
    *lock(&MONITOR) = None;
}

// -- transcript -----------------------------------------------------------------------------

#[tauri::command]
pub fn last_session(state: State<'_, AppState>) -> Option<LastSession> {
    state.last()
}

#[tauri::command]
pub fn edit_last(state: State<'_, AppState>, transcript: String) {
    state.edit_last(transcript);
}

#[tauri::command(async)]
pub fn copy_text(value: String) -> Result<()> {
    copy(&value)
}

#[tauri::command(async)]
pub fn paste_text(app: AppHandle, state: State<'_, AppState>, value: String) {
    if let Some(window) = app.get_webview_window("panel") {
        let _ = window.close();
    }
    state.send(Msg::PasteIntoTarget(value));
}

fn remote(settings: &Settings) -> Value {
    json!({
        "base_url": settings.engine.remote_url,
        "model": settings.engine.remote_model,
        "api_key": keyring::Entry::new(KEY_SERVICE, KEY_NAME).and_then(|e| e.get_password()).ok(),
        "allow_remote": settings.privacy.allow_remote,
    })
}

#[tauri::command(async)]
pub fn translate(state: State<'_, AppState>) -> Result<String> {
    let last = state.last().ok_or("Nothing has been dictated yet")?;
    let settings = state.settings();
    let mut message = json!({"type": "translate", "phrases": last.phrases});
    if settings.engine.translation == TranslationProvider::OpenaiCompatible {
        message["remote"] = remote(&settings);
    }
    state.worker.call(message).map(|v| value_text(&v))
}

#[tauri::command(async)]
pub fn enhance(state: State<'_, AppState>, value: String) -> Result<String> {
    let settings = state.settings();
    if !settings.text.enhancement {
        return Err("Enhancement is turned off".into());
    }
    let message = json!({"type": "enhance", "text": value, "remote": remote(&settings)});
    state.worker.call(message).map(|v| value_text(&v))
}

/// Opens the public Google Translate page. Called only after the user agreed to send the text.
pub fn google_translate(app: &AppHandle, transcript: &str) -> Result<()> {
    let base = "https://translate.google.com/";
    let mut url = url::Url::parse_with_params(
        base,
        [("sl", "auto"), ("tl", "en"), ("op", "translate"), ("text", transcript)],
    )
    .map_err(text)?;
    if url.as_str().len() > 7000 {
        copy(transcript)?;
        url = url::Url::parse_with_params(base, [("sl", "auto"), ("tl", "en"), ("op", "translate")])
            .map_err(text)?;
    }
    app.opener().open_url(url.as_str(), None::<&str>).map_err(text)
}

#[tauri::command(async)]
pub fn confirm_google(app: AppHandle, state: State<'_, AppState>, remember: bool) -> Result<()> {
    if remember {
        state.update(|s| s.privacy.google_translate_confirmed = true)?;
    }
    google_translate(&app, &state.last().ok_or("Nothing has been dictated yet")?.transcript)
}

#[tauri::command]
pub fn choose_menu_item(app: AppHandle, index: Option<usize>) {
    match index {
        Some(index) => windows::choose(&app, index),
        None => windows::hide_menu(&app),
    }
}

// -- privacy --------------------------------------------------------------------------------

#[tauri::command(async)]
pub fn history_list(state: State<'_, AppState>) -> Result<Vec<history::Entry>> {
    state.history.list(200).map_err(text)
}

/// Removes transcripts and the stored key. Models and settings are managed separately.
#[tauri::command(async)]
pub fn delete_local_data(state: State<'_, AppState>) -> Result<()> {
    state.history.delete_all().map_err(text)?;
    state.forget_last();
    set_api_key(None)
}

#[tauri::command(async)]
pub fn set_api_key(key: Option<String>) -> Result<()> {
    let entry = keyring::Entry::new(KEY_SERVICE, KEY_NAME).map_err(text)?;
    match key.filter(|k| !k.is_empty()) {
        Some(key) => entry.set_password(&key).map_err(text),
        None => match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(_) if entry.get_password().is_err() => Ok(()),
            Err(error) => Err(text(error)),
        },
    }
}

#[derive(Serialize)]
pub struct System {
    platform: &'static str,
    version: String,
    accessibility: bool,
    data_dir: PathBuf,
}

#[tauri::command]
pub fn system(app: AppHandle, state: State<'_, AppState>) -> System {
    System {
        platform: std::env::consts::OS,
        version: app.package_info().version.to_string(),
        accessibility: native::accessibility_granted(),
        data_dir: state.data_dir.clone(),
    }
}

#[tauri::command]
pub fn request_permission(kind: String) {
    match kind.as_str() {
        "accessibility" => {
            if !native::request_accessibility() {
                native::open_accessibility_settings();
            }
        }
        "microphone" => native::open_microphone_settings(),
        _ => {}
    }
}
