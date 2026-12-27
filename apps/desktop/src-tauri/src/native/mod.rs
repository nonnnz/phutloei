//! Everything that touches another application or the window server.
//!
//! Coordinates are the native global space: points on macOS, physical pixels on Windows.

use std::time::Duration;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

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
    let previous = clipboard.get_text().ok();
    let image = if previous.is_none() { clipboard.get_image().ok() } else { None };
    clipboard.set_text(text).map_err(|_| InsertError::FocusChanged)?;
    platform::send_paste().map_err(|_| InsertError::Interrupted)?;
    let ours = text.to_owned();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(600));
        let Ok(mut clipboard) = arboard::Clipboard::new() else { return };
        if clipboard.get_text().ok().as_deref() != Some(&ours) {
            return;
        }
        let _ = match (previous, image) {
            (Some(text), _) => clipboard.set_text(text),
            (None, Some(image)) => clipboard.set_image(image),
            (None, None) => Ok(()),
        };
    });
    Ok(())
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
