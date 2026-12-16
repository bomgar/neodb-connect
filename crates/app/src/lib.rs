//! neodb-connect application crate: wires the Tauri runtime together.
//!
//! Keep this file thin glue: logic belongs in modules with their own tests.

pub mod commands;
pub mod config;
pub mod logging;
pub mod paths;
pub mod workspace;

use tauri::Manager;

/// Starts the Tauri application. Blocks until the app exits.
///
/// # Panics
///
/// Panics if the Tauri runtime fails to start.
pub fn run() {
    let var = |key: &str| std::env::var_os(key);
    logging::init(std::env::var(logging::LOG_ENV).ok().as_deref());
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "starting neodb-connect"
    );

    let workspace = match workspace::load(var) {
        Ok(info) => info,
        Err(err) => {
            tracing::error!("{err}");
            std::process::exit(1);
        }
    };
    tracing::info!(working_dir = %workspace.working_dir_path.display(), source = ?workspace.working_dir_source, "workspace resolved");
    for problem in &workspace.problems {
        tracing::warn!("{problem}");
    }
    let title = workspace.window_title();

    tauri::Builder::default()
        .manage(workspace)
        .invoke_handler(tauri::generate_handler![
            commands::workspace_info,
            commands::log_frontend
        ])
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                window.set_title(&title)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running neodb-connect");
}
