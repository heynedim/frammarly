// For now this only opens the windows defined in tauri.conf.json.
// download.rs and selection.rs are not part of the build yet.

pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Frammarly");
}
