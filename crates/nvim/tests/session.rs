//! Integration tests against a real, headless Neovim (0.13+ must be installed).
//! The user's config, data and state are isolated in a temporary directory.

use neodb_nvim::discovery::{self, SearchContext};
use neodb_nvim::session::{IgnoreNotifications, LaunchOptions, Session, StartError};
use neodb_nvim::ui::RedrawHandler;
use neodb_nvim::version;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn system_nvim() -> PathBuf {
    let ctx = SearchContext {
        configured: None,
        path_var: std::env::var_os("PATH"),
        home: std::env::var_os("HOME").map(PathBuf::from),
    };
    discovery::find(&ctx).expect("these tests need Neovim 0.13+ installed")
}

/// Launch options with an isolated XDG environment and the given init.lua.
fn isolated(sandbox: &Path, init_lua: &str) -> LaunchOptions {
    let config = sandbox.join("config");
    std::fs::create_dir_all(config.join("nvim")).unwrap();
    std::fs::write(config.join("nvim/init.lua"), init_lua).unwrap();
    let cwd = sandbox.join("work");
    std::fs::create_dir_all(&cwd).unwrap();
    let env = [
        ("XDG_CONFIG_HOME", config),
        ("XDG_DATA_HOME", sandbox.join("data")),
        ("XDG_STATE_HOME", sandbox.join("state")),
        ("XDG_CACHE_HOME", sandbox.join("cache")),
    ];
    LaunchOptions {
        nvim: system_nvim(),
        cwd,
        width: 80,
        height: 24,
        env: env
            .into_iter()
            .map(|(k, v)| (k.into(), v.into_os_string()))
            .collect(),
    }
}

#[tokio::test]
async fn system_nvim_meets_minimum_version() {
    let found = version::probe(&system_nvim()).await.unwrap();
    assert!(found >= version::MINIMUM, "{found}");
}

#[tokio::test]
async fn starts_attached_in_cwd_with_flag() {
    let sandbox = tempfile::tempdir().unwrap();
    let opts = isolated(sandbox.path(), "");
    let mut session = Session::start(&opts, IgnoreNotifications).await.unwrap();
    assert!(session.pid().is_some());

    let info = session.info().await.unwrap();
    assert!(info.neodb_flag);
    assert_eq!(
        info.cwd.canonicalize().unwrap(),
        opts.cwd.canonicalize().unwrap()
    );
    assert!(info.version.starts_with("0.") || info.version.starts_with('1'));
    session.kill().await;
}

#[tokio::test]
async fn user_config_sees_flag() {
    let sandbox = tempfile::tempdir().unwrap();
    let opts = isolated(
        sandbox.path(),
        "vim.g.flag_seen_by_config = vim.g.neodb == true",
    );
    let mut session = Session::start(&opts, IgnoreNotifications).await.unwrap();
    // info() waits until Neovim answers, i.e. after startup (and init.lua) ran.
    session.info().await.unwrap();
    let seen = session
        .nvim
        .exec_lua("return vim.g.flag_seen_by_config", vec![])
        .await
        .unwrap();
    assert_eq!(seen.as_bool(), Some(true));
    session.kill().await;
}

#[tokio::test]
async fn missing_binary_fails_to_spawn() {
    let sandbox = tempfile::tempdir().unwrap();
    let mut opts = isolated(sandbox.path(), "");
    opts.nvim = PathBuf::from("/nonexistent/nvim");
    let Err(err) = Session::start(&opts, IgnoreNotifications).await else {
        panic!("start should fail");
    };
    assert!(matches!(err, StartError::Spawn(_)), "{err:?}");
}

#[tokio::test]
async fn typed_text_appears_in_grid() {
    let sandbox = tempfile::tempdir().unwrap();
    let opts = isolated(sandbox.path(), "");
    let frames = Arc::new(Mutex::new(0usize));
    let counter = Arc::clone(&frames);
    let handler = RedrawHandler::new(Arc::new(move |_| *counter.lock().unwrap() += 1));
    let grid = handler.grid();
    let mut session = Session::start(&opts, handler).await.unwrap();
    session.nvim.input("ihello<Esc>").await.unwrap();

    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let (size, first_row) = {
            let g = grid.lock().unwrap();
            (g.size(), g.row_text(0))
        };
        if first_row.starts_with("hello") {
            assert_eq!(size, (80, 24));
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "text never appeared; row 0 = {first_row:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(*frames.lock().unwrap() > 0);
    session.kill().await;
}

#[tokio::test]
async fn reports_a_clean_quit() {
    let sandbox = tempfile::tempdir().unwrap();
    let opts = isolated(sandbox.path(), "");
    let session = Session::start(&opts, IgnoreNotifications).await.unwrap();
    let exited = session.exited();
    // :qa ends Neovim; the request itself may fail as the connection closes.
    let _ = session.nvim.command("qa!").await;
    let info = tokio::time::timeout(Duration::from_secs(10), exited)
        .await
        .unwrap();
    assert!(info.is_clean(), "{info:?}");
}

#[tokio::test]
async fn reports_a_crash() {
    let sandbox = tempfile::tempdir().unwrap();
    let opts = isolated(sandbox.path(), "");
    let session = Session::start(&opts, IgnoreNotifications).await.unwrap();
    let pid = session.pid().unwrap();
    let exited = session.exited();
    std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status()
        .unwrap();
    let info = tokio::time::timeout(Duration::from_secs(10), exited)
        .await
        .unwrap();
    assert_eq!(info.signal, Some(9), "{info:?}");
    assert!(!info.is_clean());
}

#[tokio::test]
async fn dropping_the_session_kills_neovim() {
    let sandbox = tempfile::tempdir().unwrap();
    let opts = isolated(sandbox.path(), "");
    let session = Session::start(&opts, IgnoreNotifications).await.unwrap();
    let exited = session.exited();
    drop(session);
    let info = tokio::time::timeout(Duration::from_secs(10), exited)
        .await
        .unwrap();
    assert!(!info.is_clean(), "{info:?}");
}
