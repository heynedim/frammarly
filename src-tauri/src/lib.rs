// The app lives in the system tray. Left click on the tray icon opens the
// settings panel right next to it; clicking anywhere else hides it again.
// Right click opens a menu: copy the last fix or the sentence before it,
// switch model, settings, quit.
// The hotkey flow (copy the selection, show the fix, paste it) is in popup.rs.
// The model list and its downloads are in models.rs and download.rs;
// engine.rs runs the model.

mod autostart;
mod download;
mod engine;
mod models;
mod popup;
mod selection;
mod updater;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, Theme, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_positioner::{Position, WindowExt};

/// Let go of the hotkey while the user is choosing a new one, so pressing
/// the current one there does not fire it.
#[tauri::command]
fn pause_hotkey(app: AppHandle) -> Result<(), String> {
    app.global_shortcut().unregister_all().map_err(|e| e.to_string())
}

/// The hotkey until the UI sends the one from the settings.
const DEFAULT_HOTKEY: &str = "Ctrl+KeyH";

/// The UI owns the settings; it sends the hotkey here whenever it changes.
#[tauri::command]
fn set_hotkey(app: AppHandle, hotkey: String) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    shortcuts.unregister_all().map_err(|e| e.to_string())?;
    shortcuts.register(hotkey.as_str()).map_err(|e| e.to_string())
}

/// When the panel last hid itself because it lost focus. A click on the tray
/// icon takes focus away first, so without this the same click that closed
/// the panel would open it again.
static HIDDEN_AT: AtomicU64 = AtomicU64::new(0);

/// When the panel was last shown. On the Mac a menu bar app is not the
/// active app when its panel opens, and the panel can be told it lost focus
/// before it has really got it; that must not close it again at once.
#[cfg(target_os = "macos")]
static SHOWN_AT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
    name: String,
}

/// What the tray menu shows. The UI sends it whenever any of it changes.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrayState {
    /// The last fix and the sentence it came from.
    fixed: Option<String>,
    raw: Option<String>,
    /// Downloaded models, and the one in use.
    models: Vec<ModelEntry>,
    model_id: String,
}

/// The last fix, kept here so the menu can copy it without the panel open.
#[derive(Default)]
struct LastFix(Mutex<(Option<String>, Option<String>)>);

fn build_menu(app: &AppHandle, s: &TrayState) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    let title = format!("Frammarly v{}", app.package_info().version);
    menu.append(&MenuItem::with_id(app, "title", title, false, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "copy-fixed", "Copy Fixed", s.fixed.is_some(), None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "copy-raw", "Copy Previous Sentence", s.raw.is_some(), None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    // The model in use, opening onto every downloaded model.
    match s.models.iter().find(|m| m.id == s.model_id).or(s.models.first()) {
        None => menu.append(&MenuItem::with_id(app, "no-model", "No Model Downloaded", false, None::<&str>)?)?,
        Some(current) => {
            let models = Submenu::with_id(app, "models", &current.name, true)?;
            for m in &s.models {
                models.append(&CheckMenuItem::with_id(app, format!("model:{}", m.id), &m.name, true, m.id == s.model_id, None::<&str>)?)?;
            }
            menu.append(&models)?;
        }
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;
    Ok(menu)
}

#[tauri::command]
fn set_tray_state(app: AppHandle, last: State<LastFix>, state: TrayState) -> Result<(), String> {
    let menu = build_menu(&app, &state).map_err(|e| e.to_string())?;
    if let Some(tray) = app.tray_by_id("main") {
        tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    }
    *last.0.lock().unwrap() = (state.fixed, state.raw);
    Ok(())
}

fn show_panel(app: &AppHandle) {
    let Some(panel) = app.get_webview_window("main") else { return };
    let _ = panel.move_window(Position::TrayCenter);
    #[cfg(target_os = "macos")]
    SHOWN_AT.store(now_ms(), Ordering::Relaxed);
    // The page restarts its opening animation on this.
    let _ = app.emit("panel-open", ());
    let _ = panel.show();
    let _ = panel.set_focus();
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "quit" => {
            engine::shutdown(app);
            app.exit(0)
        }
        "settings" => {
            show_panel(app);
            let _ = app.emit("tray-settings", ());
        }
        "copy-fixed" | "copy-raw" => {
            let last = app.state::<LastFix>();
            let (fixed, raw) = last.0.lock().unwrap().clone();
            if let Some(text) = if id == "copy-fixed" { fixed } else { raw } {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    let _ = clipboard.set_text(text);
                }
            }
        }
        // The UI owns the settings; it switches the model and sends the new state back.
        _ => {
            if let Some(model) = id.strip_prefix("model:") {
                let _ = app.emit("tray-model", model.to_string());
            }
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                // On release, not press: the keys must be up before the
                // selection is copied, or the held letter would type over it.
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Released {
                        popup::trigger(app.clone());
                    }
                })
                .build(),
        )
        .manage(LastFix::default())
        .manage(popup::Session::default())
        .manage(models::Downloads::default())
        .manage(engine::Engine::default())
        .invoke_handler(tauri::generate_handler![
            autostart::get_autostart,
            autostart::set_autostart,
            set_tray_state,
            set_hotkey,
            pause_hotkey,
            models::list_models,
            models::download_model,
            models::cancel_download,
            models::delete_model,
            popup::popup_resize,
            popup::popup_accept,
            popup::popup_copy,
            popup::popup_dismiss,
            updater::check_update,
            updater::install_update,
            engine::set_engine_config
        ])
        .setup(|app| {
            // The tray icon is the bare mark, drawn light or dark to stand out on the taskbar.
            // The Mac colours it itself (a "template" image), from the dark drawing.
            let dark_ui = app.get_webview_window("main").and_then(|w| w.theme().ok()).map(|t| t == Theme::Dark).unwrap_or(true);
            let mark: &[u8] =
                if dark_ui && !cfg!(target_os = "macos") { include_bytes!("../icons/tray-light.png") } else { include_bytes!("../icons/tray-dark.png") };
            // A menu bar app: no Dock icon, no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            // A window belongs to the desktop it was made on. Without this the
            // panel and the popup open there, out of sight, when the user is
            // on another desktop or in a full-screen app.
            #[cfg(target_os = "macos")]
            for label in ["main", "overlay"] {
                if let Some(window) = app.get_webview_window(label) {
                    let _ = window.set_visible_on_all_workspaces(true);
                }
            }
            let menu = build_menu(app.handle(), &TrayState::default())?;
            let tray = TrayIconBuilder::with_id("main");
            #[cfg(target_os = "macos")]
            let tray = tray.icon_templated(Image::from_bytes(mark)?);
            #[cfg(not(target_os = "macos"))]
            let tray = tray.icon(Image::from_bytes(mark)?);
            tray.tooltip("Frammarly")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| on_menu(app, event.id.as_ref()))
                .on_tray_icon_event(|tray, event| {
                    let app = tray.app_handle();
                    tauri_plugin_positioner::on_tray_event(app, &event);
                    let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event else {
                        return;
                    };
                    let Some(panel) = app.get_webview_window("main") else { return };
                    if panel.is_visible().unwrap_or(false) {
                        let _ = panel.hide();
                    } else if now_ms().saturating_sub(HIDDEN_AT.load(Ordering::Relaxed)) > 250 {
                        show_panel(app);
                    }
                })
                .build(app)?;
            // A hotkey another app already holds is not fatal; the General tab can pick another.
            let _ = app.global_shortcut().register(DEFAULT_HOTKEY);
            engine::start_unloader(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Clicking outside the popup closes it.
            if window.label() == "overlay" {
                if let WindowEvent::Focused(false) = event {
                    popup::fade_out(window.app_handle());
                }
                return;
            }
            if window.label() != "main" {
                return;
            }
            match event {
                WindowEvent::Focused(false) => {
                    #[cfg(target_os = "macos")]
                    if now_ms().saturating_sub(SHOWN_AT.load(Ordering::Relaxed)) < 400 {
                        let _ = window.set_focus();
                        return;
                    }
                    HIDDEN_AT.store(now_ms(), Ordering::Relaxed);
                    let _ = window.hide();
                }
                // Closing the panel only hides it; Quit is in the tray menu.
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while running Frammarly")
        // However the app ends, the model must not be left running.
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                engine::shutdown(app);
            }
        });
}
