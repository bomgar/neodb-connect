//! The language server: document synchronisation and buffer information.

use crate::documents::Documents;
use serde::{Deserialize, Serialize};
use tower_lsp_server::jsonrpc::Result;
use tower_lsp_server::ls_types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    InitializeParams, InitializeResult, InitializedParams, MessageType, ServerCapabilities,
    ServerInfo, TextDocumentSyncCapability, TextDocumentSyncKind, Uri,
};
use tower_lsp_server::{Client, LanguageServer, LspService};

/// Name the server reports and the Neovim client uses.
pub const SERVER_NAME: &str = "neodb";

/// Parameters of the `neodb/bufferInfo` request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferInfoParams {
    pub uri: Uri,
}

/// Result of the `neodb/bufferInfo` request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferInfo {
    /// The connection the buffer belongs to (from its location), if any.
    pub connection_id: Option<String>,
}

/// The language server state for one client.
pub struct Backend {
    client: Client,
    documents: Documents,
}

fn path_of(uri: &Uri) -> Option<std::path::PathBuf> {
    uri.to_file_path().map(std::borrow::Cow::into_owned)
}

#[allow(clippy::unused_async_trait_impl, clippy::unused_async)] // Handlers are async by protocol.
impl Backend {
    /// Answers `neodb/bufferInfo`; works for documents that are not open, too.
    ///
    /// # Errors
    ///
    /// Never; the signature is what custom LSP methods require.
    pub async fn buffer_info(&self, params: BufferInfoParams) -> Result<BufferInfo> {
        let connection = match self.documents.get(params.uri.as_str()) {
            Some(doc) => doc.connection,
            None => path_of(&params.uri)
                .and_then(|p| crate::binding::connection_for(&p, self.documents.working_dir())),
        };
        Ok(BufferInfo {
            connection_id: connection.map(|c| c.to_string()),
        })
    }
}

#[allow(clippy::unused_async_trait_impl)] // Handlers are async by protocol.
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                ..ServerCapabilities::default()
            },
            server_info: Some(ServerInfo {
                name: SERVER_NAME.to_owned(),
                version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
            offset_encoding: None,
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(MessageType::INFO, "neodb language server ready")
            .await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let doc = params.text_document;
        self.documents
            .open(doc.uri.as_str(), path_of(&doc.uri), doc.version, doc.text);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        // Full sync: the last change carries the whole text.
        if let Some(change) = params.content_changes.into_iter().last() {
            self.documents.change(
                params.text_document.uri.as_str(),
                params.text_document.version,
                change.text,
            );
        }
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        self.documents.close(params.text_document.uri.as_str());
    }
}

/// Builds the LSP service for one client connection.
#[must_use]
pub fn service(documents: Documents) -> (LspService<Backend>, tower_lsp_server::ClientSocket) {
    LspService::build(move |client| Backend {
        client,
        documents: documents.clone(),
    })
    .custom_method("neodb/bufferInfo", Backend::buffer_info)
    .finish()
}

/// Serves one client over the given streams until it disconnects.
pub async fn serve<I, O>(input: I, output: O, documents: Documents)
where
    I: tokio::io::AsyncRead + Unpin,
    O: tokio::io::AsyncWrite,
{
    let (service, socket) = service(documents);
    tower_lsp_server::Server::new(input, output, socket)
        .serve(service)
        .await;
}
