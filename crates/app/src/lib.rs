//! neodb-connect application crate: wires the Tauri runtime together.

/// Starts the Tauri application. Blocks until the app exits.
///
/// # Panics
///
/// Panics if the Tauri runtime fails to start.
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running neodb-connect");
}
