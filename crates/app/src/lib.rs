//! neodb-connect application crate: wires the Tauri runtime together.
//!
//! Keep this file thin glue: logic belongs in modules with their own tests.

pub mod logging;

/// Starts the Tauri application. Blocks until the app exits.
///
/// # Panics
///
/// Panics if the Tauri runtime fails to start.
pub fn run() {
    logging::init(std::env::var(logging::LOG_ENV).ok().as_deref());
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "starting neodb-connect"
    );

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running neodb-connect");
}
