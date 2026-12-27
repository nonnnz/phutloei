//! Mouse buttons as shortcuts, written like keys: `Mouse4` or `Control+Mouse5`.
//!
//! The system hook exists only while a button is assigned or being recorded. It never looks at the
//! left and right buttons, movement or the keyboard. An assigned button no longer reaches the app
//! under the pointer, so "back" does not also leave the page.

use std::fmt;
use std::str::FromStr;
use std::sync::{Mutex, OnceLock};

use tauri::{AppHandle, Emitter, Manager};

use crate::controller::Msg;
use crate::native::MouseHook;
use crate::state::{lock, AppState};

pub const CONTROL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;
pub const SUPER: u8 = 8;
const MODIFIERS: [(&str, u8); 4] = [("Control", CONTROL), ("Alt", ALT), ("Shift", SHIFT), ("Super", SUPER)];

/// Button 3 is the wheel, 4 is back and 5 is forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub button: u8,
    pub modifiers: u8,
}

impl FromStr for Combo {
    type Err = ();
    fn from_str(text: &str) -> Result<Self, ()> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let button = parts.pop().and_then(|p| p.strip_prefix("Mouse")).ok_or(())?;
        let button = button.parse().ok().filter(|n| (3..=32).contains(n)).ok_or(())?;
        let mut modifiers = 0;
        for part in parts {
            modifiers |= MODIFIERS.iter().find(|(name, _)| *name == part).ok_or(())?.1;
        }
        Ok(Self { button, modifiers })
    }
}

impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, bit) in MODIFIERS {
            if self.modifiers & bit != 0 {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "Mouse{}", self.button)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Pass,
    Swallow,
    Fire(&'static str, bool),
    Recorded(Combo),
}

/// Decides what a button does. Has no I/O.
struct Router {
    bindings: Vec<(Combo, &'static str)>,
    recording: bool,
    /// Buttons whose press was taken. Their release belongs to us too, whatever changed meanwhile.
    held: Vec<(u8, Option<&'static str>)>,
}

impl Router {
    const fn new() -> Self {
        Self { bindings: Vec::new(), recording: false, held: Vec::new() }
    }

    fn event(&mut self, combo: Combo, down: bool) -> Action {
        let held = self.held.iter().position(|(b, _)| *b == combo.button).map(|i| self.held.remove(i));
        if !down {
            return match held {
                Some((_, Some(name))) => Action::Fire(name, false),
                Some((_, None)) => Action::Swallow,
                None => Action::Pass,
            };
        }
        if self.recording {
            self.recording = false;
            self.held.push((combo.button, None));
            return Action::Recorded(combo);
        }
        let Some((_, name)) = self.bindings.iter().find(|(c, _)| *c == combo) else { return Action::Pass };
        self.held.push((combo.button, Some(name)));
        Action::Fire(name, true)
    }
}

static ROUTER: Mutex<Router> = Mutex::new(Router::new());
static HOOK: Mutex<Option<MouseHook>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

/// Called by the system for each press and release. Returns true to keep it from other apps.
/// Windows drops hooks that are slow, so this only hands the work over.
fn on_button(button: u8, modifiers: u8, down: bool) -> bool {
    let action = lock(&ROUTER).event(Combo { button, modifiers }, down);
    let Some(app) = APP.get() else { return false };
    match action {
        Action::Pass => return false,
        Action::Swallow => {}
        Action::Fire(name, pressed) => app.state::<AppState>().send(Msg::Shortcut(name, pressed)),
        Action::Recorded(combo) => {
            std::thread::spawn(move || app.emit_to("settings", "mouse_shortcut", combo.to_string()));
        }
    }
    true
}

/// Replaces all assignments. Fails if the system does not allow watching the mouse.
pub fn assign(app: &AppHandle, bindings: Vec<(Combo, &'static str)>, recording: bool) -> Result<(), ()> {
    let _ = APP.set(app.clone());
    let needed = recording || !bindings.is_empty();
    {
        let mut router = lock(&ROUTER);
        router.bindings = bindings;
        router.recording = recording;
    }
    let mut hook = lock(&HOOK);
    if !needed {
        *hook = None;
    } else if hook.is_none() {
        *hook = Some(MouseHook::start(on_button)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combo(text: &str) -> Combo {
        text.parse().unwrap()
    }

    #[test]
    fn text_round_trip() {
        for text in ["Mouse4", "Control+Alt+Mouse5", "Super+Mouse3"] {
            assert_eq!(combo(text).to_string(), text);
        }
        // Left and right must stay usable.
        for text in ["Mouse1", "Mouse2", "Mouse", "Mouse99", "Hyper+Mouse4", "Control+K", ""] {
            assert!(text.parse::<Combo>().is_err(), "{text}");
        }
    }

    #[test]
    fn takes_only_assigned_buttons() {
        let mut r = Router::new();
        r.bindings = vec![(combo("Mouse4"), "dictate")];
        assert_eq!(r.event(combo("Mouse4"), true), Action::Fire("dictate", true));
        assert_eq!(r.event(combo("Mouse4"), false), Action::Fire("dictate", false));
        for other in ["Mouse5", "Control+Mouse4"] {
            assert_eq!(r.event(combo(other), true), Action::Pass);
            assert_eq!(r.event(combo(other), false), Action::Pass);
        }
    }

    #[test]
    fn release_follows_its_press() {
        let mut r = Router::new();
        r.bindings = vec![(combo("Control+Mouse5"), "push_to_talk")];
        assert_eq!(r.event(combo("Control+Mouse5"), true), Action::Fire("push_to_talk", true));
        r.bindings.clear();
        // Control was let go first, and the assignment is gone. Talking must still stop.
        assert_eq!(r.event(combo("Mouse5"), false), Action::Fire("push_to_talk", false));
    }

    #[test]
    fn records_one_press() {
        let mut r = Router::new();
        r.recording = true;
        assert_eq!(r.event(combo("Mouse5"), true), Action::Recorded(combo("Mouse5")));
        assert_eq!(r.event(combo("Mouse5"), false), Action::Swallow);
        assert_eq!(r.event(combo("Mouse5"), true), Action::Pass);
    }
}
