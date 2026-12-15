//! New versions. The app asks GitHub which version is the latest (the only
//! request it makes that the user did not start, and one the General tab can
//! switch off), and installs it when the user says so. A download is only
//! installed if it carries the signature made with this project's key.

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

#[derive(Clone, Serialize)]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

/// The version that can be installed, or None when this one is the latest.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| u.version))
}

/// Download the new version, install it and start it. Progress arrives as
/// `update-progress` events. On Windows the installer takes over and this
/// app is closed by it; elsewhere the app restarts itself.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let Some(update) = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let mut downloaded = 0u64;
    let progress = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress.emit("update-progress", Progress { downloaded, total });
            },
            // The model must not hold the old files open while they are replaced.
            {
                let app = app.clone();
                move || crate::engine::shutdown(&app)
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}
