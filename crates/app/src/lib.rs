//! neodb-connect application crate: wires the Tauri runtime together.
//!
//! Keep this file thin glue: logic belongs in modules with their own tests.

pub mod commands;
pub mod config;
pub mod editor;
pub mod fonts;
pub mod logging;
pub mod paths;
pub mod workspace;

use tauri::{Emitter, Manager};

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

    let loaded = match workspace::load(var) {
        Ok(loaded) => loaded,
        Err(err) => {
            tracing::error!("{err}");
            std::process::exit(1);
        }
    };
    let workspace = loaded.info;
    tracing::info!(working_dir = %workspace.working_dir_path.display(), source = ?workspace.working_dir_source, "workspace resolved");
    for problem in &workspace.problems {
        tracing::warn!("{problem}");
    }
    let title = workspace.window_title();
    let launch_input = editor::LaunchInput {
        configured_nvim: loaded.config.nvim.clone(),
        path_var: var("PATH"),
        home: loaded.dirs.home.clone(),
        working_dir: workspace.working_dir_path.clone(),
        env: Vec::new(),
    };

    tauri::Builder::default()
        .manage(workspace)
        .manage(editor::Editor::default())
        .manage(fonts::IconFonts::default())
        .invoke_handler(tauri::generate_handler![
            commands::workspace_info,
            commands::editor_status,
            commands::editor_attach,
            commands::editor_input,
            commands::editor_resize,
            commands::editor_mouse,
            commands::editor_font_fallbacks,
            commands::log_frontend
        ])
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                window.set_title(&title)?;
            }
            let handle = app.handle().clone();
            // Warm the icon font cache while Neovim starts.
            let fonts_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                fonts_handle
                    .state::<fonts::IconFonts>()
                    .get_or_detect(fonts::detect_icon_fallbacks)
                    .await;
            });
            let sink_handle = handle.clone();
            let handler = neodb_nvim::ui::RedrawHandler::new(std::sync::Arc::new(move |frame| {
                sink_handle.state::<editor::Editor>().send_frame(&frame);
            }));
            handle
                .state::<editor::Editor>()
                .set_grid(Some(handler.grid()));
            tauri::async_runtime::spawn(async move {
                let (status, session) = editor::launch(launch_input, handler).await;
                match &status {
                    editor::EditorStatus::Failed { message } => {
                        tracing::error!("editor failed to start: {message}");
                    }
                    other => tracing::info!(status = ?other, "editor started"),
                }
                let editor = handle.state::<editor::Editor>();
                editor.set_session(session).await;
                let status = editor.set_status(status);
                if let Err(err) = handle.emit(editor::STATUS_EVENT, status) {
                    tracing::error!("cannot publish editor status: {err}");
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running neodb-connect");
}
