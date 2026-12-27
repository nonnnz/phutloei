//! Everything that touches another application or the window server.
//!
//! Coordinates are the native global space: points on macOS, physical pixels on Windows.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

#[cfg(target_os = "macos")]
#[path = "macos_mouse.rs"]
mod mouse;
#[cfg(windows)]
#[path = "windows_mouse.rs"]
mod mouse;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

pub use mouse::MouseHook;

#[cfg(windows)]
pub use platform::show_without_activating;
pub use platform::{
    accessibility_granted, cursor, focused, mouse_down, open_accessibility_settings,
    open_microphone_settings, request_accessibility, work_area, Target,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InsertError {
    /// Nothing was typed; safe to try again later.
    #[error("focus moved to another field")]
    FocusChanged,
    #[error("this is a password field")]
    Secure,
    #[error("permission to type into other apps is missing")]
    NoPermission,
    #[error("the app is running as administrator")]
    Elevated,
    /// Some text may already have been typed; must not be retried.
    #[error("typing was interrupted")]
    Interrupted,
}

/// Types text into the target, checking before every chunk that it still has focus.
pub fn type_text(target: &Target, text: &str) -> Result<(), InsertError> {
    preflight(target)?;
    for (i, chunk) in chunks(text, 20).into_iter().enumerate() {
        if i > 0 && !target.is_frontmost() {
            return Err(InsertError::Interrupted);
        }
        platform::send_unicode(chunk).map_err(|_| InsertError::Interrupted)?;
        std::thread::sleep(Duration::from_millis(4));
    }
    Ok(())
}

/// Pastes text, then puts the previous clipboard back unless something newer was copied.
pub fn paste_text(target: &Target, text: &str) -> Result<(), InsertError> {
    preflight(target)?;
    let mut clipboard = arboard::Clipboard::new().map_err(|_| InsertError::FocusChanged)?;
    let turn = {
        let mut saved = SAVED.lock().unwrap_or_else(PoisonError::into_inner);
        // While a restore is pending the clipboard holds our own text, not the user's.
        if saved.content.is_none() {
            saved.content = Some(match clipboard.get_text() {
                Ok(text) => Content::Text(text),
                Err(_) => clipboard.get_image().map_or(Content::Other, Content::Image),
            });
        }
        saved.turn += 1;
        saved.turn
    };
    let ours = text.to_owned();
    std::thread::spawn(move || restore(turn, &ours));
    clipboard.set_text(text).map_err(|_| InsertError::FocusChanged)?;
    platform::send_paste().map_err(|_| InsertError::Interrupted)?;
    // The app reads the clipboard after this returns; the next phrase must not replace it yet.
    std::thread::sleep(PASTE_SETTLE);
    Ok(())
}

const PASTE_SETTLE: Duration = Duration::from_millis(200);
const RESTORE_AFTER: Duration = Duration::from_millis(800);

enum Content {
    Text(String),
    Image(arboard::ImageData<'static>),
    Other,
}

struct Saved {
    turn: u64,
    content: Option<Content>,
}

static SAVED: Mutex<Saved> = Mutex::new(Saved { turn: 0, content: None });

/// Puts the user's clipboard back once pasting has been quiet for a moment.
fn restore(turn: u64, ours: &str) {
    std::thread::sleep(RESTORE_AFTER);
    let mut saved = SAVED.lock().unwrap_or_else(PoisonError::into_inner);
    if saved.turn != turn {
        return;
    }
    let content = saved.content.take();
    let Ok(mut clipboard) = arboard::Clipboard::new() else { return };
    // Someone copied something else in the meantime; that wins.
    if clipboard.get_text().ok().as_deref() != Some(ours) {
        return;
    }
    let _ = match content {
        Some(Content::Text(text)) => clipboard.set_text(text),
        Some(Content::Image(image)) => clipboard.set_image(image),
        Some(Content::Other) | None => Ok(()),
    };
}

fn preflight(target: &Target) -> Result<(), InsertError> {
    if !accessibility_granted() {
        return Err(InsertError::NoPermission);
    }
    let now = focused().ok_or(InsertError::FocusChanged)?;
    if !target.same_field(&now) {
        return Err(InsertError::FocusChanged);
    }
    if now.secure {
        return Err(InsertError::Secure);
    }
    if now.elevated {
        return Err(InsertError::Elevated);
    }
    Ok(())
}

/// Splits into pieces of at most `limit` UTF-16 units without separating a Thai base letter
/// from the vowels and tone marks that follow it.
fn chunks(text: &str, limit: usize) -> Vec<&str> {
    let (mut out, mut start, mut cluster, mut units) = (vec![], 0, 0, 0);
    for (i, c) in text.char_indices() {
        if !matches!(c, '\u{0e31}' | '\u{0e33}'..='\u{0e3a}' | '\u{0e47}'..='\u{0e4e}' | '\u{0300}'..='\u{036f}' | '\u{200d}' | '\u{fe0f}')
        {
            cluster = i;
        }
        units += c.len_utf16();
        if units > limit && cluster > start {
            out.push(&text[start..cluster]);
            start = cluster;
            units = text[start..i + c.len_utf8()].encode_utf16().count();
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_keep_thai_clusters_together_and_lose_nothing() {
        let text = "ช่วยสร้าง API ด้วย FastAPI แล้วเชื่อมต่อกับ PostgreSQL ให้หน่อยครับ 👍 น้ำ".repeat(5);
        let parts = chunks(&text, 20);
        assert_eq!(parts.concat(), text);
        for p in &parts {
            assert!(p.encode_utf16().count() <= 20);
            let first = p.chars().next().unwrap();
            assert!(!('\u{0e47}'..='\u{0e4e}').contains(&first), "{p:?}");
        }
        assert!(chunks("", 20).is_empty());
    }
}
