//! The model list and its downloads. The catalog (catalog.json) is built
//! into the app; model files live in `<app data>/models`. A .gguf file put
//! there by hand is listed too.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::download;

#[derive(Clone, Deserialize, Serialize)]
pub struct Language {
    code: String,
    name: String,
    native: String,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    name: String,
    note_en: String,
    language_count: String,
    /// What the makers say it covers: "100+ languages".
    /// `languages` below holds the best known of them as codes, looked up in the catalog's language table.
    languages: Vec<String>,
    filename: String,
    url: String,
    sha256: String,
    size: u64,
    /// 1 to 3, a rough guide next to the other models in the list: how soon
    /// a fix comes back, and how much it gets right.
    speed: u8,
    accuracy: u8,
    recommended: bool,
}

#[derive(Deserialize)]
struct EngineAsset {
    asset: String,
    sha256: String,
}

/// The llama.cpp release that runs the models, with its download for each
/// kind of computer, keyed "<system>-<processor>" ("macos-aarch64").
#[derive(Deserialize)]
struct EngineEntry {
    repo: String,
    tag: String,
    assets: HashMap<String, EngineAsset>,
}

#[derive(Deserialize)]
struct Catalog {
    engine: EngineEntry,
    languages: Vec<Language>,
    models: Vec<Entry>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(include_str!("../catalog.json")).expect("catalog.json is valid"))
}

fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map(|dir| dir.join("models")).map_err(|e| e.to_string())
}

/// The engine download for this computer: (repository, tag, file, sha256).
pub fn engine_release() -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    let e = &catalog().engine;
    let mine = e.assets.get(&format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH))?;
    Some((e.repo.as_str(), e.tag.as_str(), mine.asset.as_str(), mine.sha256.as_str()))
}

/// The file name behind a model id, or None for an id that is not a model.
/// A hand-added model's id carries its file name, and that name comes from
/// the page, so it is only taken when it is a bare .gguf name: nothing that
/// could point outside the models folder ("..", a path, a Windows "D:name").
fn filename_of(id: &str) -> Option<&str> {
    match id.strip_prefix("custom:") {
        Some(name) => {
            let bare = std::path::Path::new(name).file_name().and_then(|n| n.to_str()) == Some(name);
            (bare && name.ends_with(".gguf") && !name.contains(['/', '\\', ':'])).then_some(name)
        }
        None => catalog().models.iter().find(|m| m.id == id).map(|m| m.filename.as_str()),
    }
}

/// The file of a downloaded model.
pub fn file_of(app: &AppHandle, id: &str) -> Option<PathBuf> {
    Some(models_dir(app).ok()?.join(filename_of(id)?)).filter(|p| p.is_file())
}

/// One row of the Model tab. Mirrors `ModelInfo` in src/api.ts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    id: String,
    name: String,
    note: String,
    language_count: String,
    languages: Vec<Language>,
    size: u64,
    /// 0 for a model added by hand: nothing is known about it.
    speed: u8,
    accuracy: u8,
    recommended: bool,
    downloaded: bool,
    custom: bool,
}

#[tauri::command]
pub fn list_models(app: AppHandle) -> Result<Vec<ModelInfo>, String> {
    let dir = models_dir(&app)?;
    let cat = catalog();
    let mut list: Vec<ModelInfo> = cat
        .models
        .iter()
        .map(|m| ModelInfo {
            id: m.id.clone(),
            name: m.name.clone(),
            note: m.note_en.clone(),
            language_count: m.language_count.clone(),
            languages: m.languages.iter().filter_map(|code| cat.languages.iter().find(|l| &l.code == code).cloned()).collect(),
            size: m.size,
            speed: m.speed,
            accuracy: m.accuracy,
            recommended: m.recommended,
            downloaded: dir.join(&m.filename).is_file(),
            custom: false,
        })
        .collect();

    // Model files the user put in the folder themselves.
    if let Ok(files) = std::fs::read_dir(&dir) {
        for file in files.flatten() {
            let path = file.path();
            let Some(filename) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if path.extension().and_then(|e| e.to_str()) != Some("gguf") || cat.models.iter().any(|m| m.filename == filename) {
                continue;
            }
            list.push(ModelInfo {
                id: format!("custom:{filename}"),
                name: filename.trim_end_matches(".gguf").to_owned(),
                note: String::new(),
                language_count: String::new(),
                languages: Vec::new(),
                size: file.metadata().map(|m| m.len()).unwrap_or(0),
                speed: 0,
                accuracy: 0,
                recommended: false,
                downloaded: true,
                custom: true,
            });
        }
    }
    Ok(list)
}

/// Downloads in flight, each with the flag that cancels it.
#[derive(Default)]
pub struct Downloads(Mutex<HashMap<String, Arc<AtomicBool>>>);

#[derive(Clone, Serialize)]
struct Progress<'a> {
    id: &'a str,
    downloaded: u64,
    total: Option<u64>,
}

#[derive(Clone, Serialize)]
struct Done<'a> {
    id: &'a str,
    error: Option<String>,
}

/// Start downloading a catalog model. Progress arrives as `download-progress`
/// events and the end, with or without an error, as `download-done`.
#[tauri::command]
pub fn download_model(app: AppHandle, downloads: State<Downloads>, id: String) -> Result<(), String> {
    let entry = catalog().models.iter().find(|m| m.id == id).ok_or("unknown model")?;
    let dest = models_dir(&app)?.join(&entry.filename);
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = downloads.0.lock().unwrap();
        if running.contains_key(&id) {
            return Ok(());
        }
        running.insert(id.clone(), cancel.clone());
    }

    tauri::async_runtime::spawn(async move {
        let client = reqwest::Client::new();
        let mut last: Option<Instant> = None;
        let result = download::download(&client, &entry.url, &dest, Some(&entry.sha256), &cancel, |downloaded, total| {
            // A few updates a second are plenty for a progress bar.
            if last.is_none_or(|t| t.elapsed() >= Duration::from_millis(100)) || Some(downloaded) == total {
                last = Some(Instant::now());
                let _ = app.emit("download-progress", Progress { id: &id, downloaded, total });
            }
        })
        .await;
        // Fetch what runs the model too, so the first fix does not have to wait for it.
        let result = match result {
            Ok(()) => crate::engine::ensure(&app).await.map(|_| ()),
            failed => failed,
        };
        app.state::<Downloads>().0.lock().unwrap().remove(&id);
        let _ = app.emit("download-done", Done { id: &id, error: result.err() });
    });
    Ok(())
}

/// Stop a download. What has arrived stays on disk and the next try resumes it.
#[tauri::command]
pub fn cancel_download(downloads: State<Downloads>, id: String) {
    if let Some(cancel) = downloads.0.lock().unwrap().get(&id) {
        cancel.store(true, Ordering::Relaxed);
    }
}

/// Delete a downloaded model, and any unfinished download of it.
#[tauri::command]
pub async fn delete_model(app: AppHandle, id: String) -> Result<(), String> {
    // A model that is loaded holds its file open, and Windows will not delete an open file.
    crate::engine::unload(&app).await;
    let dir = models_dir(&app)?;
    let path = dir.join(filename_of(&id).ok_or("unknown model")?);
    let _ = std::fs::remove_file(download::partial_path(&path));
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::filename_of;

    #[test]
    fn a_model_id_never_points_outside_the_models_folder() {
        assert_eq!(filename_of("custom:my-model.gguf"), Some("my-model.gguf"));
        for id in ["custom:..", "custom:../x.gguf", "custom:a\\x.gguf", "custom:D:x.gguf", "custom:notes.txt", "custom:", "nothing-like-this"] {
            assert_eq!(filename_of(id), None, "{id}");
        }
        // Every catalog file is a bare name too.
        for m in &super::catalog().models {
            assert_eq!(filename_of(&format!("custom:{}", m.filename)), Some(m.filename.as_str()));
        }
    }
}
