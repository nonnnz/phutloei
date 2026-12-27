//! Global shortcuts. Only registered combinations are ever observed; there is no key logging.

use std::collections::{BTreeMap, HashMap};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::controller::Msg;
use crate::mouse::{self, Combo};
use crate::settings::Shortcuts;
use crate::state::{lock, AppState};

pub const NAMES: [&str; 9] = [
    "dictate",
    "push_to_talk",
    "cancel",
    "commit",
    "copy_last",
    "paste_last",
    "translate_last",
    "toggle_overlay",
    "open_settings",
];

/// Problems that can be found without asking the system.
pub fn validate(shortcuts: &Shortcuts) -> BTreeMap<String, String> {
    let (mut errors, mut seen) = (BTreeMap::new(), HashMap::new());
    for (name, keys) in shortcuts.all().into_iter().filter(|(_, k)| !k.is_empty()) {
        if let Ok(combo) = keys.parse::<Combo>() {
            if let Some(other) = seen.insert(combo.to_string(), name) {
                errors.insert(name.into(), format!("Already used for {}", other.replace('_', " ")));
            }
            continue;
        }
        match keys.parse::<Shortcut>() {
            Err(_) => drop(errors.insert(name.into(), "This is not a valid shortcut".into())),
            Ok(s) if s.mods.is_empty() && !is_function_key(keys) => {
                errors.insert(name.into(), "Add Control, Alt, Shift or Command".into());
            }
            Ok(s) => {
                if let Some(other) = seen.insert(s.id().to_string(), name) {
                    errors.insert(name.into(), format!("Already used for {}", other.replace('_', " ")));
                }
            }
        }
    }
    errors
}

fn is_function_key(keys: &str) -> bool {
    keys.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok())
}

pub fn pause(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
    // Without permission only the keyboard can be recorded.
    let _ = mouse::assign(app, vec![], true);
}

pub fn register(app: &AppHandle, shortcuts: &Shortcuts) {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    let mut errors = validate(shortcuts);
    let mut buttons = Vec::new();
    for (name, keys) in shortcuts.all() {
        if keys.is_empty() || errors.contains_key(name) {
            continue;
        }
        if let Ok(combo) = keys.parse::<Combo>() {
            buttons.push((combo, name));
            continue;
        }
        let result = manager.on_shortcut(keys, move |app, _, event| {
            app.state::<AppState>().send(Msg::Shortcut(name, event.state == ShortcutState::Pressed));
        });
        if result.is_err() {
            errors.insert(name.into(), "Another app is using this shortcut".into());
        }
    }
    let names: Vec<_> = buttons.iter().map(|(_, name)| *name).collect();
    if mouse::assign(app, buttons, false).is_err() {
        for name in names {
            errors.insert(name.into(), "Allow Accessibility in Setup to use mouse buttons".into());
        }
    }
    *lock(&app.state::<AppState>().shortcut_errors) = errors;
}

const MENU_KEYS: [(&str, &str); 6] = [
    ("Escape", "dismiss"),
    ("Control+Alt+ArrowRight", "next"),
    ("Control+Alt+ArrowDown", "next"),
    ("Control+Alt+ArrowLeft", "previous"),
    ("Control+Alt+ArrowUp", "previous"),
    ("Control+Alt+Enter", "choose"),
];

/// While the action menu is visible these keys control it, without taking focus from the app.
pub fn register_menu_keys(app: &AppHandle) {
    let manager = app.global_shortcut();
    for (keys, action) in MENU_KEYS {
        let _ = manager.unregister(keys);
        let _ = manager.on_shortcut(keys, move |app, _, event| {
            if event.state == ShortcutState::Pressed {
                crate::windows::menu_key(app, action);
            }
        });
    }
}

pub fn release_menu_keys(app: &AppHandle) {
    let settings = app.state::<AppState>().settings();
    register(app, &settings.shortcuts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_menu_keys_parse() {
        assert!(validate(&Shortcuts::default()).is_empty());
        for (keys, _) in MENU_KEYS {
            keys.parse::<Shortcut>().unwrap();
        }
    }

    #[test]
    fn finds_conflicts() {
        let s = Shortcuts {
            commit: "Alt+Control+Space".into(),
            copy_last: "A".into(),
            paste_last: "Banana+Q".into(),
            open_settings: "F9".into(),
            translate_last: "Mouse4".into(),
            toggle_overlay: "Mouse4".into(),
            ..Default::default()
        };
        let errors = validate(&s);
        assert_eq!(
            errors.keys().collect::<Vec<_>>(),
            ["commit", "copy_last", "paste_last", "toggle_overlay"]
        );
        assert_eq!(errors["commit"], "Already used for dictate");
    }

    #[test]
    fn command_line_actions() {
        let run = |a: &str| crate::controller::command_line(&["phutloei".into(), a.into()]);
        assert_eq!(run("--toggle"), Some("dictate"));
        assert_eq!(run("--copy-last"), Some("copy_last"));
        assert_eq!((run("--rm"), run("toggle")), (None, None));
    }
}
