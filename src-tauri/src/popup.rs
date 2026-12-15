//! What happens when the hotkey is pressed: copy the selection out of the
//! app in front, work out the fix, and show it in the popup next to the
//! mouse pointer. Enter then pastes the fix over the selection.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewWindow};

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
    /// Opened by pointing at the tick, not by the hotkey: the popup does
    /// not take the keyboard, so it shows no key hints.
    live: bool,
}

impl PopupState {
    fn of(kind: &'static str) -> Self {
        PopupState { kind, original: None, corrected: None, message: None, live: false }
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
    /// Opened by the tick (watch.rs), which also does the replacing.
    live: bool,
}

/// The popup currently on screen, if any.
#[derive(Default)]
pub struct Session(Mutex<Option<Pending>>);

static BUSY: AtomicBool = AtomicBool::new(false);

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

    // Read the selection by copying it, then give the clipboard back.
    let saved = selection::clipboard_text();
    selection::clear_clipboard();
    let copied = selection::send_copy().ok().and_then(|_| selection::wait_for_clipboard_text(Duration::from_millis(500)));
    restore_clipboard(saved);

    let session = app.state::<Session>();
    let Some(original) = copied.filter(|t| !t.trim().is_empty()) else {
        *session.0.lock().unwrap() = Some(Pending { cursor, fix: None, live: false });
        let _ = app.emit("popup", PopupState::of("empty"));
        return;
    };

    // Show the spinner while the model works out the fix.
    *session.0.lock().unwrap() = Some(Pending { cursor, fix: None, live: false });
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

    *session.0.lock().unwrap() = Some(Pending { cursor, fix, live: false });
    // The popup page draws this and answers with popup_resize, which shows the window.
    let _ = app.emit("popup", state);
}

/// Add a fix to the Recent tab and the tray menu.
pub fn record(app: &AppHandle, original: &str, corrected: &str) {
    let _ = app.emit("fix-made", FixMade { original: original.to_owned(), corrected: corrected.to_owned() });
}

/// Open the popup for a sentence the tick is offering to improve, above `anchor`.
pub fn show_live(app: &AppHandle, anchor: PhysicalPosition<f64>, original: String, corrected: String) {
    *app.state::<Session>().0.lock().unwrap() = Some(Pending { cursor: anchor, fix: Some((original.clone(), corrected.clone())), live: true });
    let _ = app.emit("popup", PopupState { original: Some(original), corrected: Some(corrected), live: true, ..PopupState::of("done") });
}

/// Whether the popup on screen is one the tick opened.
pub fn live_open(app: &AppHandle) -> bool {
    app.state::<Session>().0.lock().unwrap().as_ref().is_some_and(|p| p.live)
}

/// Show a window without giving it the keyboard, so the user keeps typing where they were.
pub fn show_quietly(window: &WebviewWindow) {
    #[cfg(windows)]
    if let Ok(handle) = window.hwnd() {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
        unsafe {
            let _ = ShowWindow(HWND(handle.0 as _), SW_SHOWNOACTIVATE);
        }
        return;
    }
    let _ = window.show();
}

/// Paste `text` into the app in front, then give the clipboard back.
pub fn paste(text: &str) {
    let saved = selection::clipboard_text();
    if selection::set_clipboard(text).is_ok() && selection::send_paste().is_ok() {
        // Give the app time to read the clipboard before it changes back.
        thread::sleep(Duration::from_millis(250));
    }
    restore_clipboard(saved);
}

/// Top-left corner for a popup of `height` logical pixels: just above the
/// pointer, below it if there is no room, and always inside the screen.
fn place(app: &AppHandle, cursor: PhysicalPosition<f64>, height: f64) -> PhysicalPosition<i32> {
    let (scale, left, top, right, bottom) = match app.monitor_from_point(cursor.x, cursor.y) {
        Ok(Some(m)) => {
            let (x, y) = (m.position().x as f64, m.position().y as f64);
            (m.scale_factor(), x, y, x + m.size().width as f64, y + m.size().height as f64)
        }
        _ => (1.0, f64::MIN, f64::MIN, f64::MAX, f64::MAX),
    };
    let (w, h) = (WIDTH * scale, height * scale);
    let mut y = cursor.y - h - 16.0 * scale;
    if y < top {
        y = cursor.y + 24.0 * scale;
    }
    let x = (cursor.x - 24.0 * scale).min(right - w).max(left);
    let y = y.min(bottom - h).max(top);
    PhysicalPosition::new(x as i32, y as i32)
}

/// Hide the popup and forget what it was showing.
pub fn close(app: &AppHandle) {
    app.state::<Session>().0.lock().unwrap().take();
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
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
    let _ = overlay.set_size(LogicalSize::new(WIDTH, height));
    let _ = overlay.set_position(place(&app, pending.cursor, height));
    // Only a fix the hotkey asked for needs the keyboard (Enter, C, Tab,
    // Esc). The one-line notices and the tick's popup leave the user's
    // app in front.
    if pending.live {
        show_quietly(&overlay);
    } else {
        let _ = overlay.show();
        if pending.fix.is_some() {
            let _ = overlay.set_focus();
        }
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
    let (fix, live) = session.0.lock().unwrap().as_ref().map_or((None, false), |p| (p.fix.clone(), p.live));
    close(&app);
    if live {
        // The tick knows which sentence this was; it selects and replaces it.
        #[cfg(windows)]
        crate::watch::accept();
        return;
    }
    let Some((_, corrected)) = fix else { return };
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        paste(&corrected);
    });
}
