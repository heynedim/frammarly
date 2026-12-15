//! What happens when the hotkey is pressed: copy the selection out of the
//! app in front, work out the fix, and show it in the popup next to the
//! mouse pointer. Enter then pastes the fix over the selection.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State};

use crate::{engine, selection};

/// Width of the popup window, in logical pixels. Matches #popup in overlay.css.
const WIDTH: f64 = 440.0;

/// What the popup page draws. Mirrors `PopupState` in src/api.ts.
#[derive(Clone, Serialize)]
struct PopupState {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    original: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    corrected: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

impl PopupState {
    fn of(kind: &'static str) -> Self {
        PopupState { kind, original: None, corrected: None, message: None }
    }
}

#[derive(Clone, Serialize)]
struct FixMade {
    original: String,
    corrected: String,
}

struct Pending {
    /// Where the mouse was when the hotkey fired; the popup opens there.
    cursor: PhysicalPosition<f64>,
    /// (original, corrected) when there is something to replace.
    fix: Option<(String, String)>,
}

/// The popup currently on screen, if any.
#[derive(Default)]
pub struct Session(Mutex<Option<Pending>>);

static BUSY: AtomicBool = AtomicBool::new(false);

/// On the Mac a window that takes the keyboard makes this app the active
/// one, and closing it does not give the keyboard back. So the app the
/// user was in is remembered when the hotkey fires and made active again
/// when the popup closes.
#[cfg(target_os = "macos")]
mod front {
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
    use std::sync::atomic::{AtomicI32, Ordering};

    static PID: AtomicI32 = AtomicI32::new(0);

    pub fn remember() {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication();
        PID.store(app.map_or(0, |a| a.processIdentifier()), Ordering::Relaxed);
    }

    pub fn restore() {
        let pid = PID.load(Ordering::Relaxed);
        if pid == 0 || pid as u32 == std::process::id() {
            return;
        }
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
}

/// Put `text` back on the clipboard, or empty it if there was none.
/// Only text survives: a copied image or file is lost to the hotkey.
fn restore_clipboard(saved: Option<String>) {
    match saved {
        Some(text) => {
            let _ = selection::set_clipboard(&text);
        }
        None => selection::clear_clipboard(),
    }
}

/// Called when the hotkey is released.
pub fn trigger(app: AppHandle) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        run(&app);
        BUSY.store(false, Ordering::SeqCst);
    });
}

fn run(app: &AppHandle) {
    let Some(overlay) = app.get_webview_window("overlay") else { return };
    if overlay.is_visible().unwrap_or(false) {
        return;
    }
    let cursor = app.cursor_position().unwrap_or(PhysicalPosition::new(0.0, 0.0));
    let session = app.state::<Session>();

    #[cfg(target_os = "macos")]
    {
        front::remember();
        // Copying and pasting in other apps is done with simulated keys,
        // which macOS lets through only with this permission. The first
        // call also opens the system's own request for it.
        if !macos_accessibility_client::accessibility::application_is_trusted_with_prompt() {
            *session.0.lock().unwrap() = Some(Pending { cursor, fix: None });
            let message = "Frammarly needs the Accessibility permission to read and replace your selection. Allow it in System Settings, Privacy & Security, Accessibility, then press the shortcut again.";
            let _ = app.emit("popup", PopupState { message: Some(message.into()), ..PopupState::of("error") });
            return;
        }
    }

    // Read the selection by copying it, then give the clipboard back.
    let saved = selection::clipboard_text();
    selection::clear_clipboard();
    let copied = selection::send_copy().ok().and_then(|_| selection::wait_for_clipboard_text(Duration::from_millis(500)));
    restore_clipboard(saved);

    let Some(original) = copied.filter(|t| !t.trim().is_empty()) else {
        *session.0.lock().unwrap() = Some(Pending { cursor, fix: None });
        let _ = app.emit("popup", PopupState::of("empty"));
        return;
    };

    // Show the spinner while the model works out the fix.
    *session.0.lock().unwrap() = Some(Pending { cursor, fix: None });
    let _ = app.emit("popup", PopupState::of("working"));

    let corrected = match engine::fix_blocking(app, &original) {
        Ok(text) => text,
        Err(message) => {
            let _ = app.emit("popup", PopupState { message: Some(message), ..PopupState::of("error") });
            return;
        }
    };
    let (state, fix) = if corrected == original {
        (PopupState::of("clean"), None)
    } else {
        record(app, &original, &corrected);
        (PopupState { original: Some(original.clone()), corrected: Some(corrected.clone()), ..PopupState::of("done") }, Some((original, corrected)))
    };

    *session.0.lock().unwrap() = Some(Pending { cursor, fix });
    // The popup page draws this and answers with popup_resize, which shows the window.
    let _ = app.emit("popup", state);
}

/// Add a fix to the Recent tab and the tray menu.
fn record(app: &AppHandle, original: &str, corrected: &str) {
    let _ = app.emit("fix-made", FixMade { original: original.to_owned(), corrected: corrected.to_owned() });
}

/// Paste `text` into the app in front, then give the clipboard back.
fn paste(text: &str) {
    let saved = selection::clipboard_text();
    if selection::set_clipboard(text).is_ok() && selection::send_paste().is_ok() {
        // Give the app time to read the clipboard before it changes back.
        thread::sleep(Duration::from_millis(250));
    }
    restore_clipboard(saved);
}

/// The part of a screen a window may cover, in physical pixels, and its scale.
#[derive(Clone, Copy)]
struct Area {
    scale: f64,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

/// The screen the pointer is on, without its taskbar, Dock or menu bar.
/// A pointer on the very edge can be on no screen at all as far as the system
/// is concerned; then the nearest screen is used, so there is always one.
fn screen_at(app: &AppHandle, cursor: PhysicalPosition<f64>) -> Option<Area> {
    let area = |m: &tauri::Monitor| {
        let (at, size) = (m.work_area().position, m.work_area().size);
        Area { scale: m.scale_factor(), left: at.x as f64, top: at.y as f64, right: at.x as f64 + size.width as f64, bottom: at.y as f64 + size.height as f64 }
    };
    if let Ok(Some(m)) = app.monitor_from_point(cursor.x, cursor.y) {
        return Some(area(&m));
    }
    let away = |a: &Area| {
        let dx = (a.left - cursor.x).max(cursor.x - a.right).max(0.0);
        let dy = (a.top - cursor.y).max(cursor.y - a.bottom).max(0.0);
        dx * dx + dy * dy
    };
    let screens: Vec<Area> = app.available_monitors().ok()?.iter().map(area).collect();
    screens.into_iter().min_by(|a, b| away(a).total_cmp(&away(b))).or_else(|| app.primary_monitor().ok().flatten().map(|m| area(&m)))
}

/// Room left between the popup and the edge of the screen, in logical pixels.
const MARGIN: f64 = 8.0;

/// The tallest a popup may be on this screen, in logical pixels.
fn tallest(area: Area) -> f64 {
    ((area.bottom - area.top) / area.scale - 2.0 * MARGIN).max(1.0)
}

/// Top-left corner for a popup of `height` logical pixels: just above the
/// pointer, below it if there is no room, and always inside the screen.
fn place(area: Area, cursor: PhysicalPosition<f64>, height: f64) -> PhysicalPosition<i32> {
    let s = area.scale;
    let (w, h, margin) = (WIDTH * s, height * s, MARGIN * s);
    let mut y = cursor.y - h - 16.0 * s;
    if y < area.top + margin {
        y = cursor.y + 24.0 * s;
    }
    // max last: on a screen too small for the popup, its top-left corner is the part that stays visible.
    let x = (cursor.x - 24.0 * s).min(area.right - margin - w).max(area.left + margin);
    let y = y.min(area.bottom - margin - h).max(area.top + margin);
    PhysicalPosition::new(x.round() as i32, y.round() as i32)
}

/// Hide the popup and forget what it was showing.
pub fn close(app: &AppHandle) {
    app.state::<Session>().0.lock().unwrap().take();
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
    #[cfg(target_os = "macos")]
    front::restore();
}

/// Close the popup with its fade: the page fades and then calls
/// popup_dismiss. If the page does not answer, close it anyway.
pub fn fade_out(app: &AppHandle) {
    if app.state::<Session>().0.lock().unwrap().is_none() {
        return;
    }
    let _ = app.emit("popup-closing", ());
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(400));
        let stuck = app.get_webview_window("overlay").is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_focused().unwrap_or(false));
        if stuck {
            close(&app);
        }
    });
}

/// The popup page has drawn its content and reports how tall it is.
#[tauri::command]
pub fn popup_resize(app: AppHandle, session: State<Session>, height: f64) {
    let Some(overlay) = app.get_webview_window("overlay") else { return };
    let guard = session.0.lock().unwrap();
    let Some(pending) = guard.as_ref() else { return };
    if let Some(area) = screen_at(&app, pending.cursor) {
        let height = height.min(tallest(area));
        // Onto the right screen first: a size in logical pixels is worked out
        // with the scale of the screen the window is on, and the popup may
        // have last been shown on a screen with another scale.
        let at = place(area, pending.cursor, height);
        let _ = overlay.set_position(at);
        let _ = overlay.set_size(tauri::PhysicalSize::new((WIDTH * area.scale).round() as u32, (height * area.scale).round() as u32));
        let _ = overlay.set_position(at);
    } else {
        let _ = overlay.set_size(LogicalSize::new(WIDTH, height));
    }
    let _ = overlay.show();
    // Only a fix needs the keyboard (Enter, C, Tab, Esc); the one-line
    // notices leave the user's app in front and close themselves.
    if pending.fix.is_some() {
        let _ = overlay.set_focus();
    }
}

#[tauri::command]
pub fn popup_dismiss(app: AppHandle) {
    close(&app);
}

#[tauri::command]
pub fn popup_copy(app: AppHandle, session: State<Session>) {
    if let Some((_, corrected)) = session.0.lock().unwrap().as_ref().and_then(|p| p.fix.clone()) {
        let _ = selection::set_clipboard(&corrected);
    }
    close(&app);
}

/// Replace the selection with the fix: hide the popup so the user's app is
/// in front again, then paste. One paste is one Ctrl+Z in that app.
#[tauri::command]
pub fn popup_accept(app: AppHandle, session: State<Session>) {
    let fix = session.0.lock().unwrap().as_ref().and_then(|p| p.fix.clone());
    close(&app);
    let Some((_, corrected)) = fix else { return };
    thread::spawn(move || {
        // Time for the user's app to be in front again.
        thread::sleep(Duration::from_millis(if cfg!(target_os = "macos") { 250 } else { 150 }));
        paste(&corrected);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wherever the pointer is, the whole popup is on the screen.
    #[test]
    fn the_popup_stays_on_the_screen() {
        let screens = [
            Area { scale: 1.0, left: 0.0, top: 0.0, right: 1920.0, bottom: 1040.0 },
            Area { scale: 1.5, left: 0.0, top: 0.0, right: 2560.0, bottom: 1368.0 },
            // A second screen to the left of and above the first one.
            Area { scale: 2.0, left: -3840.0, top: -400.0, right: 0.0, bottom: 1700.0 },
            Area { scale: 1.25, left: 1920.0, top: 38.0, right: 3286.0, bottom: 768.0 },
        ];
        for area in screens {
            for height in [44.0, 160.0, 320.0, tallest(area)] {
                for fx in [0.0, 0.01, 0.5, 0.99, 1.0] {
                    for fy in [0.0, 0.01, 0.5, 0.99, 1.0] {
                        let cursor = PhysicalPosition::new(area.left + (area.right - area.left) * fx, area.top + (area.bottom - area.top) * fy);
                        let at = place(area, cursor, height);
                        let (x, y) = (at.x as f64, at.y as f64);
                        let (w, h) = (WIDTH * area.scale, height * area.scale);
                        assert!(x >= area.left && y >= area.top && x + w <= area.right + 1.0 && y + h <= area.bottom + 1.0, "{x},{y} {w}x{h} in {},{} .. {},{}", area.left, area.top, area.right, area.bottom);
                    }
                }
            }
        }
    }

    /// It sits above the pointer when there is room, below it when there is not.
    #[test]
    fn above_the_pointer_or_else_below() {
        let area = Area { scale: 1.0, left: 0.0, top: 0.0, right: 1920.0, bottom: 1040.0 };
        assert!(place(area, PhysicalPosition::new(900.0, 600.0), 160.0).y + 160 <= 600);
        assert!(place(area, PhysicalPosition::new(900.0, 60.0), 160.0).y > 60);
    }
}
