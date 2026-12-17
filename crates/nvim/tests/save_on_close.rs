//! Saving modified buffers before quitting, against a real headless Neovim
//! (0.13+). The user's config, data and state are isolated in a temporary
//! directory (swap files go to its state directory).

use querymoon_nvim::Value;
use querymoon_nvim::discovery::{self, SearchContext};
use querymoon_nvim::session::{
    IgnoreNotifications, LaunchOptions, QuitOutcome, SAVE_TIMEOUT, Session, UnsavedBuffer,
    save_and_quit,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn isolated(sandbox: &Path) -> LaunchOptions {
    let config = sandbox.join("config");
    std::fs::create_dir_all(config.join("nvim")).unwrap();
    std::fs::write(config.join("nvim/init.lua"), "").unwrap();
    let cwd = sandbox.join("work");
    std::fs::create_dir_all(&cwd).unwrap();
    // Neovim reports its cwd with symlinks resolved (macOS: /var -> /private/var);
    // buffer names must use the same spelling to be shown relative to it.
    let cwd = cwd.canonicalize().unwrap();
    let ctx = SearchContext {
        configured: None,
        path_var: std::env::var_os("PATH"),
        home: std::env::var_os("HOME").map(PathBuf::from),
    };
    let env = [
        ("XDG_CONFIG_HOME", config),
        ("XDG_DATA_HOME", sandbox.join("data")),
        ("XDG_STATE_HOME", sandbox.join("state")),
        ("XDG_CACHE_HOME", sandbox.join("cache")),
    ];
    LaunchOptions {
        nvim: discovery::find(&ctx).expect("these tests need Neovim 0.13+ installed"),
        cwd,
        width: 80,
        height: 24,
        env: env
            .into_iter()
            .map(|(k, v)| (k.into(), v.into_os_string()))
            .collect(),
    }
}

async fn start(sandbox: &Path) -> (Session, PathBuf) {
    let opts = isolated(sandbox);
    let session = Session::start(&opts, IgnoreNotifications).await.unwrap();
    session.info().await.unwrap();
    (session, opts.cwd)
}

/// Opens `path` (or a new unnamed buffer) and replaces its text, leaving it modified.
async fn edit(session: &Session, path: Option<&Path>, text: &str) {
    let lua = r#"
local path, text = ...
if path == "" then vim.cmd("enew") else vim.cmd.edit(vim.fn.fnameescape(path)) end
vim.api.nvim_buf_set_lines(0, 0, -1, false, { text })
"#;
    let path = path.map_or(String::new(), |p| p.display().to_string());
    session
        .nvim
        .exec_lua(lua, vec![Value::from(path), Value::from(text)])
        .await
        .unwrap();
}

fn swap_files(sandbox: &Path) -> Vec<PathBuf> {
    let dir = sandbox.join("state/nvim/swap");
    std::fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |entries| entries.map(|e| e.unwrap().path()).collect(),
    )
}

async fn current_buffer_name(session: &Session) -> String {
    session
        .nvim
        .exec_lua("return vim.api.nvim_buf_get_name(0)", vec![])
        .await
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn modified_files_are_written_and_neovim_quits_without_swap_files() {
    let sandbox = tempfile::tempdir().unwrap();
    let (session, cwd) = start(sandbox.path()).await;
    let first = cwd.join("first.sql");
    let second = cwd.join("second.sql");
    std::fs::write(&first, "old").unwrap();
    edit(&session, Some(&first), "select 1;").await;
    edit(&session, Some(&second), "select 2;").await; // a new file
    // A scratch buffer is never written and does not block quitting.
    session
        .nvim
        .exec_lua(
            "local b = vim.api.nvim_create_buf(true, true) \
             vim.api.nvim_buf_set_lines(b, 0, -1, false, { 'scratch' })",
            vec![],
        )
        .await
        .unwrap();
    assert!(!swap_files(sandbox.path()).is_empty(), "swap files exist");

    let outcome = save_and_quit(&session.nvim, session.exited(), SAVE_TIMEOUT).await;

    let QuitOutcome::Quit(info) = &outcome else {
        panic!("{outcome:?}");
    };
    assert!(info.is_clean(), "{info:?}");
    assert!(outcome.may_close());
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "select 1;\n");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "select 2;\n");
    assert_eq!(swap_files(sandbox.path()), Vec::<PathBuf>::new());
}

#[tokio::test]
async fn nothing_modified_just_quits() {
    let sandbox = tempfile::tempdir().unwrap();
    let (session, _) = start(sandbox.path()).await;
    let outcome = save_and_quit(&session.nvim, session.exited(), SAVE_TIMEOUT).await;
    assert!(matches!(outcome, QuitOutcome::Quit(info) if info.is_clean()));
}

#[tokio::test]
async fn unnamed_and_unwritable_buffers_keep_neovim_running() {
    let sandbox = tempfile::tempdir().unwrap();
    let (mut session, cwd) = start(sandbox.path()).await;
    let saved = cwd.join("saved.sql");
    let locked = cwd.join("locked.sql");
    std::fs::write(&locked, "old").unwrap();
    edit(&session, Some(&saved), "saved").await;
    edit(&session, Some(&locked), "changed").await;
    session.nvim.command("setlocal readonly").await.unwrap();
    let missing = cwd.join("no/such/dir/file.sql");
    edit(&session, Some(&missing), "lost?").await;
    edit(&session, None, "unnamed").await;

    let outcome = save_and_quit(&session.nvim, session.exited(), SAVE_TIMEOUT).await;

    let QuitOutcome::Unsaved(unsaved) = &outcome else {
        panic!("{outcome:?}");
    };
    assert!(!outcome.may_close());
    assert_eq!(unsaved.len(), 3, "{unsaved:?}");
    assert_eq!(
        unsaved[0],
        UnsavedBuffer {
            name: "locked.sql".into(),
            reason: "is read-only".into()
        }
    );
    assert_eq!(unsaved[1].name, "no/such/dir/file.sql");
    assert!(unsaved[1].reason.starts_with("E212:"), "{unsaved:?}");
    assert!(unsaved[2].name.starts_with("[No Name]"), "{unsaved:?}");
    assert_eq!(unsaved[2].reason, "has no file name");
    // Other buffers were still saved, and Neovim keeps running showing the
    // first problem.
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), "saved\n");
    assert_eq!(std::fs::read_to_string(&locked).unwrap(), "old");
    // (Shown right after answering.)
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !current_buffer_name(&session).await.ends_with("locked.sql") {
        assert!(tokio::time::Instant::now() < deadline, "problem not shown");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let message = session
        .nvim
        .exec_lua("return vim.fn.execute('messages')", vec![])
        .await
        .unwrap();
    let message = message.as_str().unwrap();
    assert!(message.contains("not closing"), "{message}");
    assert!(message.contains("[No Name]"), "{message}");
    session.kill().await;
}

#[tokio::test]
async fn a_failing_write_hook_keeps_neovim_running() {
    let sandbox = tempfile::tempdir().unwrap();
    let (mut session, cwd) = start(sandbox.path()).await;
    session
        .nvim
        .exec_lua(
            "vim.api.nvim_create_autocmd('BufWriteCmd', { pattern = '*.acw', \
             callback = function() error('formatter broke') end })",
            vec![],
        )
        .await
        .unwrap();
    let file = cwd.join("file.acw");
    edit(&session, Some(&file), "x").await;
    let outcome = save_and_quit(&session.nvim, session.exited(), SAVE_TIMEOUT).await;
    let QuitOutcome::Unsaved(unsaved) = &outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(unsaved.len(), 1, "{unsaved:?}");
    assert_eq!(unsaved[0].name, "file.acw");
    session.kill().await;
}

#[tokio::test]
async fn a_lua_error_keeps_neovim_running_and_is_shown() {
    let sandbox = tempfile::tempdir().unwrap();
    let (mut session, _) = start(sandbox.path()).await;
    session
        .nvim
        .exec_lua(
            "_G.load = function() error('broken environment') end",
            vec![],
        )
        .await
        .unwrap();
    let outcome = save_and_quit(&session.nvim, session.exited(), SAVE_TIMEOUT).await;
    let QuitOutcome::Refused(message) = &outcome else {
        panic!("{outcome:?}");
    };
    assert!(message.contains("broken environment"), "{message}");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let messages = session
            .nvim
            .exec_lua("return vim.fn.execute('messages')", vec![])
            .await
            .unwrap();
        if messages.as_str().unwrap().contains("saving failed") {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "{messages}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    session.kill().await;
}

#[tokio::test]
async fn a_visible_prompt_keeps_neovim_running() {
    let sandbox = tempfile::tempdir().unwrap();
    let (mut session, cwd) = start(sandbox.path()).await;
    edit(&session, Some(&cwd.join("f.sql")), "x").await;
    // A multi-line message waits for "Press ENTER".
    session.nvim.input(":echo \"one\\ntwo\"<CR>").await.unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let mode = session.nvim.get_mode().await.unwrap();
        if querymoon_nvim::session::is_at_prompt(&mode) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "no prompt");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let outcome = save_and_quit(&session.nvim, session.exited(), SAVE_TIMEOUT).await;
    assert_eq!(outcome, QuitOutcome::Prompt);
    assert!(!outcome.may_close());
    session.kill().await;
}

#[tokio::test]
async fn a_hung_neovim_does_not_block_closing() {
    let sandbox = tempfile::tempdir().unwrap();
    let (mut session, _) = start(sandbox.path()).await;
    let nvim = session.nvim.clone();
    tokio::spawn(async move {
        let _ = nvim.exec_lua("vim.uv.sleep(3000)", vec![]).await;
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let outcome = save_and_quit(&session.nvim, session.exited(), Duration::from_secs(1)).await;
    assert!(matches!(outcome, QuitOutcome::NoAnswer(_)), "{outcome:?}");
    assert!(outcome.may_close());
    session.kill().await;
}
