//! Reading the selected text and replacing it, through the clipboard and
//! simulated copy/paste keystrokes (the same trick Handy uses to paste).

use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::time::Duration;

#[cfg(target_os = "macos")]
const MODIFIER: Key = Key::Meta;
#[cfg(not(target_os = "macos"))]
const MODIFIER: Key = Key::Control;

// Layout-independent key codes for C and V where the platform has them.
#[cfg(target_os = "windows")]
const KEY_C: Key = Key::Other(0x43);
#[cfg(target_os = "windows")]
const KEY_V: Key = Key::Other(0x56);
#[cfg(target_os = "macos")]
const KEY_C: Key = Key::Other(8);
#[cfg(target_os = "macos")]
const KEY_V: Key = Key::Other(9);
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const KEY_C: Key = Key::Unicode('c');
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const KEY_V: Key = Key::Unicode('v');

fn chord(key: Key) -> Result<(), String> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| format!("keyboard: {e}"))?;
    // The user may still be holding the hotkey's modifiers; lift them so the
    // target app sees a plain Ctrl+C / Ctrl+V.
    for k in [Key::Shift, Key::Alt, Key::Meta, Key::Control] {
        let _ = enigo.key(k, Direction::Release);
    }
    enigo.key(MODIFIER, Direction::Press).map_err(|e| format!("keyboard: {e}"))?;
    let res = enigo.key(key, Direction::Click);
    let _ = enigo.key(MODIFIER, Direction::Release);
    res.map_err(|e| format!("keyboard: {e}"))
}

pub fn send_copy() -> Result<(), String> {
    chord(KEY_C)
}

pub fn send_paste() -> Result<(), String> {
    chord(KEY_V)
}

pub fn clipboard_text() -> Option<String> {
    Clipboard::new().ok()?.get_text().ok()
}

pub fn clear_clipboard() {
    if let Ok(mut cb) = Clipboard::new() {
        let _ = cb.clear();
    }
}

pub fn set_clipboard(text: &str) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| format!("clipboard: {e}"))?;
    cb.set_text(text.to_owned()).map_err(|e| format!("clipboard: {e}"))
}

/// Wait until the clipboard holds some text (after a copy keystroke).
pub async fn wait_for_clipboard_text(timeout: Duration) -> Option<String> {
    let step = Duration::from_millis(30);
    let mut waited = Duration::ZERO;
    while waited < timeout {
        tokio::time::sleep(step).await;
        waited += step;
        if let Some(t) = clipboard_text() {
            if !t.is_empty() {
                return Some(t);
            }
        }
    }
    None
}
