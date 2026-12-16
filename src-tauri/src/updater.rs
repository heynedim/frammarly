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
    match app.updater().map_err(|e| e.to_string())?.check().await {
        Ok(update) => Ok(update.map(|u| u.version)),
        // A release without the file the updater reads. If it is the version
        // that is running there is nothing newer, and that is all that was asked.
        Err(e) => match latest_release().await {
            Some(latest) if latest == app.package_info().version.to_string() => Ok(None),
            _ => Err(e.to_string()),
        },
    }
}

/// The version of the latest release, read from where its page redirects
/// to (".../releases/tag/v0.1.3"). None when GitHub cannot be reached.
async fn latest_release() -> Option<String> {
    let page = reqwest::Client::new().head(RELEASES).timeout(std::time::Duration::from_secs(10)).send().await.ok()?;
    page.url().path().rsplit_once("/tag/v").map(|(_, version)| version.to_owned())
}
const RELEASES: &str = "https://github.com/heynedim/frammarly/releases/latest";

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
