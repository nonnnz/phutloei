//! Versioned settings. Unknown or broken files never stop the app from starting.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const VERSION: u64 = 1;

macro_rules! settings {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $field:ident: $ty:ty = $default:expr),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name { $($(#[$fm])* pub $field: $ty),* }
        impl Default for $name {
            fn default() -> Self { Self { $($field: $default),* } }
        }
    };
}

macro_rules! choice {
    ($name:ident { $first:ident, $($rest:ident),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { #[default] $first, $($rest),* }
    };
}

choice!(Theme { System, Light, Dark });
choice!(ActivationMode { Toggle, PushToTalk });
choice!(OutputMode { Insert, Review, CopyOnly });
choice!(InsertMethod { Type, Paste });
choice!(OverlayPosition { Bottom, Top });
choice!(MenuStyle { Radial, Linear });
choice!(MenuPlacement { Beside, Centered });
choice!(TranslationProvider { Local, OpenaiCompatible });
choice!(RadialAction { Copy, Translate, GoogleTranslate, Edit, PasteAgain });

settings!(General {
    start_at_login: bool = false,
    language: String = "en".into(),
    check_updates: bool = false,
    onboarded: bool = false,
});

settings!(Shortcuts {
    dictate: String = "Control+Alt+Space".into(),
    push_to_talk: String = String::new(),
    cancel: String = "Control+Alt+Escape".into(),
    commit: String = "Control+Alt+Enter".into(),
    copy_last: String = String::new(),
    paste_last: String = String::new(),
    translate_last: String = String::new(),
    toggle_overlay: String = String::new(),
    open_settings: String = String::new(),
});

impl Shortcuts {
    pub fn all(&self) -> [(&'static str, &str); 9] {
        [
            ("dictate", &self.dictate),
            ("push_to_talk", &self.push_to_talk),
            ("cancel", &self.cancel),
            ("commit", &self.commit),
            ("copy_last", &self.copy_last),
            ("paste_last", &self.paste_last),
            ("translate_last", &self.translate_last),
            ("toggle_overlay", &self.toggle_overlay),
            ("open_settings", &self.open_settings),
        ]
    }
}

settings!(Dictation {
    activation: ActivationMode = ActivationMode::Toggle,
    output: OutputMode = OutputMode::Insert,
    insert_method: InsertMethod = InsertMethod::Type,
    space_between_phrases: bool = true,
});

settings!(Audio {
    /// Empty means the system default microphone.
    device: String = String::new(),
    silence_ms: u32 = 700,
    min_speech_ms: u32 = 160,
    max_segment_ms: u32 = 20_000,
    vad_threshold: f32 = 0.5,
    pre_roll_ms: u32 = 320,
    post_roll_ms: u32 = 320,
    sounds: bool = false,
});

settings!(Appearance {
    theme: Theme = Theme::System,
    accent: String = "#3f7d6e".into(),
    font_family: String = String::new(),
    font_size: u32 = 15,
    overlay_width: u32 = 560,
    overlay_position: OverlayPosition = OverlayPosition::Bottom,
    overlay_opacity: f32 = 0.96,
    show_overlay: bool = true,
    show_waveform: bool = true,
    show_timer: bool = false,
    reduced_motion: bool = false,
});

settings!(Menu {
    enabled: bool = true,
    style: MenuStyle = MenuStyle::Radial,
    placement: MenuPlacement = MenuPlacement::Beside,
    /// Clockwise from the top.
    actions: Vec<RadialAction> = vec![
        RadialAction::Copy, RadialAction::Translate, RadialAction::GoogleTranslate, RadialAction::Edit,
    ],
    timeout_ms: u32 = 3000,
    pause_on_hover: bool = true,
    size: u32 = 208,
});

settings!(Engine {
    model: String = "visai-streaming-ctc".into(),
    /// Zero chooses automatically.
    threads: u32 = 0,
    device: String = "cpu".into(),
    /// Zero keeps the model loaded.
    retention_minutes: u32 = 15,
    preload: bool = true,
    translation: TranslationProvider = TranslationProvider::Local,
    remote_url: String = "http://localhost:11434/v1".into(),
    remote_model: String = String::new(),
});

settings!(Text {
    normalize: bool = true,
    script_spacing: bool = true,
    vocabulary: bool = true,
    spelling: bool = false,
    punctuation: bool = true,
    numbers: bool = false,
    fillers: bool = false,
    enhancement: bool = false,
    packs: Vec<String> = ["software", "ai", "devops", "security", "business", "general"]
        .map(String::from).to_vec(),
    personal: BTreeMap<String, String> = BTreeMap::new(),
});

settings!(Privacy {
    history: bool = false,
    allow_remote: bool = false,
    google_translate_confirmed: bool = false,
});

settings!(Settings {
    version: u64 = VERSION,
    general: General = General::default(),
    shortcuts: Shortcuts = Shortcuts::default(),
    dictation: Dictation = Dictation::default(),
    audio: Audio = Audio::default(),
    appearance: Appearance = Appearance::default(),
    menu: Menu = Menu::default(),
    engine: Engine = Engine::default(),
    text: Text = Text::default(),
    privacy: Privacy = Privacy::default(),
});

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("these settings were written by a newer version of Phutloei")]
    TooNew,
    #[error("the settings file is not valid: {0}")]
    Invalid(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Settings {
    pub fn parse(text: &str) -> Result<Self, SettingsError> {
        let mut settings: Settings = serde_json::from_value(migrate(serde_json::from_str(text)?)?)?;
        settings.clamp();
        Ok(settings)
    }

    /// Loads settings. A file that cannot be read is kept as a backup and defaults are used.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else { return Self::default() };
        Self::parse(&text).unwrap_or_else(|error| {
            log::warn!("settings were reset: {error}");
            let _ = std::fs::copy(path, path.with_extension("backup.json"));
            Self::default()
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Write-then-rename, so a crash cannot leave a half-written file.
        let temp: PathBuf = path.with_extension("tmp");
        std::fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(temp, path)?;
        Ok(())
    }

    /// Keeps hand-edited or imported values inside ranges the engine accepts.
    pub fn clamp(&mut self) {
        let a = &mut self.audio;
        a.silence_ms = a.silence_ms.clamp(200, 3000);
        a.min_speech_ms = a.min_speech_ms.clamp(0, 1000);
        a.max_segment_ms = a.max_segment_ms.clamp(3000, 60_000);
        a.pre_roll_ms = a.pre_roll_ms.clamp(0, 1000);
        a.post_roll_ms = a.post_roll_ms.clamp(0, 1000);
        a.vad_threshold = a.vad_threshold.clamp(0.1, 0.9);
        let v = &mut self.appearance;
        v.font_size = v.font_size.clamp(11, 28);
        v.overlay_width = v.overlay_width.clamp(280, 1000);
        v.overlay_opacity = v.overlay_opacity.clamp(0.4, 1.0);
        self.menu.timeout_ms = self.menu.timeout_ms.clamp(1000, 20_000);
        self.menu.size = self.menu.size.clamp(160, 320);
        self.menu.actions.truncate(6);
        self.engine.threads = self.engine.threads.min(32);
    }

    /// The part of the settings the worker needs.
    pub fn worker_config(&self, vocabulary: BTreeMap<String, String>) -> Value {
        let (a, t) = (&self.audio, &self.text);
        serde_json::json!({
            "model": self.engine.model,
            "threads": self.engine.threads,
            "device": self.engine.device,
            "retention_minutes": self.engine.retention_minutes,
            "endpoint": {
                "silence_ms": a.silence_ms, "min_speech_ms": a.min_speech_ms,
                "max_segment_ms": a.max_segment_ms, "threshold": a.vad_threshold,
                "pre_roll_ms": a.pre_roll_ms, "post_roll_ms": a.post_roll_ms,
            },
            "text": {
                "normalize": t.normalize, "script_spacing": t.script_spacing,
                "vocabulary": t.vocabulary, "spelling": t.spelling,
                "punctuation": t.punctuation, "numbers": t.numbers, "fillers": t.fillers,
            },
            "vocabulary": vocabulary,
        })
    }
}

/// Applies one step per version. Add `n => { ...; n + 1 }` arms as the format changes.
fn migrate(mut value: Value) -> Result<Value, SettingsError> {
    let version = value.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version > VERSION {
        return Err(SettingsError::TooNew);
    }
    if version == 0 {
        // Pre-release files had no version and called the menu section "radial".
        if let Some(object) = value.as_object_mut() {
            if let Some(menu) = object.remove("radial") {
                object.entry("menu").or_insert(menu);
            }
        }
    }
    if let Some(object) = value.as_object_mut() {
        object.insert("version".into(), VERSION.into());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_use_defaults_and_unknown_fields_are_ignored() {
        let s = Settings::parse(r#"{"version":1,"audio":{"silence_ms":900},"future":1}"#).unwrap();
        assert_eq!(s.audio.silence_ms, 900);
        assert_eq!(s.audio.post_roll_ms, Audio::default().post_roll_ms);
    }

    #[test]
    fn migrates_unversioned_files() {
        let s = Settings::parse(r#"{"radial":{"timeout_ms":5000}}"#).unwrap();
        assert_eq!((s.version, s.menu.timeout_ms), (VERSION, 5000));
    }

    #[test]
    fn rejects_newer_and_clamps_extreme_values() {
        assert!(matches!(Settings::parse(r#"{"version":999}"#), Err(SettingsError::TooNew)));
        let s = Settings::parse(r#"{"version":1,"audio":{"silence_ms":1,"vad_threshold":9}}"#).unwrap();
        assert_eq!((s.audio.silence_ms, s.audio.vad_threshold), (200, 0.9));
    }

    #[test]
    fn round_trips_and_keeps_a_backup_of_broken_files() {
        let dir = std::env::temp_dir().join(format!("phutloei-{}", uuid::Uuid::new_v4()));
        let path = dir.join("settings.json");
        let mut s = Settings::default();
        s.text.personal.insert("โคเด็กซ์".into(), "Codex".into());
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        std::fs::write(&path, "{oops").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert_eq!(std::fs::read_to_string(dir.join("settings.backup.json")).unwrap(), "{oops");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn private_by_default() {
        let s = Settings::default();
        assert!(!s.privacy.history && !s.privacy.allow_remote && !s.text.enhancement);
        assert!(!s.general.check_updates);
    }
}
