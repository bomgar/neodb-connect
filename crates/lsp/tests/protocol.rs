//! Drives the language server through the LSP wire protocol, like Neovim does.

use neodb_lsp::Documents;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

struct Client<R, W> {
    reader: BufReader<R>,
    writer: W,
    next_id: i64,
}

impl<R: AsyncRead + Unpin, W: AsyncWrite + Unpin> Client<R, W> {
    fn new(reader: R, writer: W) -> Self {
        Self {
            reader: BufReader::new(reader),
            writer,
            next_id: 1,
        }
    }

    async fn send(&mut self, message: Value) {
        let body = message.to_string();
        let frame = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        self.writer.write_all(frame.as_bytes()).await.unwrap();
        self.writer.flush().await.unwrap();
    }

    async fn read(&mut self) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            self.reader.read_line(&mut line).await.unwrap();
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("Content-Length: ") {
                length = value.parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        self.reader.read_exact(&mut body).await.unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    /// Sends a request and returns its result, skipping server notifications.
    async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        loop {
            let message = tokio::time::timeout(Duration::from_secs(5), self.read())
                .await
                .expect("response in time");
            if message["id"] == id {
                assert!(message.get("error").is_none(), "{message}");
                return message["result"].clone();
            }
        }
    }

    async fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}))
            .await;
    }

    async fn initialize(&mut self) -> Value {
        let result = self
            .request("initialize", json!({"processId": null, "capabilities": {}}))
            .await;
        self.notify("initialized", json!({})).await;
        result
    }
}

fn uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

fn in_memory(documents: &Documents) -> Client<impl AsyncRead + Unpin, impl AsyncWrite + Unpin> {
    let (client_end, server_end) = tokio::io::duplex(64 * 1024);
    let (server_read, server_write) = tokio::io::split(server_end);
    let docs = documents.clone();
    tokio::spawn(async move { neodb_lsp::server::serve(server_read, server_write, docs).await });
    let (read, write) = tokio::io::split(client_end);
    Client::new(read, write)
}

/// Waits until `check` holds (notifications are processed asynchronously).
async fn eventually(check: impl Fn() -> bool) {
    for _ in 0..200 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("condition not reached");
}

#[tokio::test]
async fn initialize_reports_capabilities() {
    let docs = Documents::new(Path::new("/w"));
    let mut client = in_memory(&docs);
    let result = client.initialize().await;
    assert_eq!(result["serverInfo"]["name"], "neodb");
    assert_eq!(result["capabilities"]["textDocumentSync"], 1);
    assert_eq!(client.request("shutdown", Value::Null).await, Value::Null);
}

#[tokio::test]
async fn tracks_documents_and_their_connection() {
    let dir = tempfile::tempdir().unwrap();
    let wd = dir.path();
    let file = wd.join("connections/local/sql/q.sql");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let docs = Documents::new(wd);
    let mut client = in_memory(&docs);
    client.initialize().await;

    let uri = uri(&file);
    client
        .notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": uri, "languageId": "sql", "version": 1, "text": "select 1"}}),
        )
        .await;
    let info = client
        .request("neodb/bufferInfo", json!({"uri": uri}))
        .await;
    assert_eq!(info, json!({"connectionId": "local"}));
    assert_eq!(docs.get(&uri).unwrap().text, "select 1");

    client
        .notify(
            "textDocument/didChange",
            json!({"textDocument": {"uri": uri, "version": 2}, "contentChanges": [{"text": "select 2"}]}),
        )
        .await;
    eventually(|| docs.get(&uri).is_some_and(|d| d.version == 2)).await;
    assert_eq!(docs.get(&uri).unwrap().text, "select 2");

    client
        .notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": uri}}),
        )
        .await;
    eventually(|| docs.is_empty()).await;
}

#[tokio::test]
async fn buffer_info_for_unopened_and_unbound_files() {
    let docs = Documents::new(Path::new("/w"));
    let mut client = in_memory(&docs);
    client.initialize().await;
    let bound = client
        .request(
            "neodb/bufferInfo",
            json!({"uri": "file:///w/connections/pg/sql/x.sql"}),
        )
        .await;
    assert_eq!(bound, json!({"connectionId": "pg"}));
    let unbound = client
        .request("neodb/bufferInfo", json!({"uri": "file:///tmp/x.sql"}))
        .await;
    assert_eq!(unbound, json!({"connectionId": null}));
}

#[tokio::test]
async fn serves_clients_on_a_unix_socket() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lsp.sock");
    std::fs::write(&path, "stale").unwrap();
    let docs = Documents::new(dir.path());
    let socket = neodb_lsp::socket::LspSocket::bind(&path, docs).unwrap();
    assert_eq!(socket.path(), path);

    for _ in 0..2 {
        let stream = tokio::net::UnixStream::connect(&path).await.unwrap();
        let (read, write) = tokio::io::split(stream);
        let mut client = Client::new(read, write);
        assert_eq!(client.initialize().await["serverInfo"]["name"], "neodb");
    }
    drop(socket);
    assert!(!path.exists());
}
