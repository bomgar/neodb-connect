//! The language server: document synchronisation, buffer information, and running
//! SQL (commands, code actions, progress, diagnostics).

use crate::documents::Documents;
use crate::execute::{
    CANCEL_COMMAND, CancelArgs, Executor, PlannedStatement, RUN_COMMAND, RunArgs, RunMode,
    RunOutcome, RunRequest, failure_diagnostic, plan,
};
use crate::position::Encoding;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use tower_lsp_server::jsonrpc::{Error, Result};
use tower_lsp_server::ls_types::{
    CodeAction, CodeActionOrCommand, CodeActionParams, CodeActionProviderCapability,
    CodeActionResponse, Command, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, ExecuteCommandOptions, ExecuteCommandParams, InitializeParams,
    InitializeResult, InitializedParams, LSPAny, MessageType, ProgressToken, ServerCapabilities,
    ServerInfo, TextDocumentSyncCapability, TextDocumentSyncKind, Uri,
};
use tower_lsp_server::{Client, LanguageServer, LspService};

/// Name the server reports and the Neovim client uses.
pub const SERVER_NAME: &str = "neodb";

/// Message for running SQL in a file that belongs to no connection.
pub const NOT_BOUND: &str = "This file belongs to no connection: SQL files under \
    connections/<id>/sql/ in the working directory run on that connection.";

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

/// What every client session of the server shares with the app.
#[derive(Clone)]
pub struct Context {
    pub documents: Documents,
    pub executor: Arc<dyn Executor>,
}

/// Settings negotiated with one client.
#[derive(Default)]
struct Negotiated {
    encoding: Mutex<Encoding>,
    progress: AtomicBool,
}

/// The language server state for one client.
pub struct Backend {
    client: Client,
    context: Context,
    negotiated: Arc<Negotiated>,
}

fn path_of(uri: &Uri) -> Option<std::path::PathBuf> {
    uri.to_file_path().map(std::borrow::Cow::into_owned)
}

fn single_argument<T: serde::de::DeserializeOwned>(params: ExecuteCommandParams) -> Result<T> {
    let argument = params
        .arguments
        .into_iter()
        .next()
        .ok_or_else(|| Error::invalid_params("missing command argument"))?;
    serde_json::from_value(argument).map_err(|e| Error::invalid_params(e.to_string()))
}

static NEXT_PROGRESS: AtomicU64 = AtomicU64::new(1);

/// Starts work-done progress for a run, if the client supports it.
async fn begin_progress(
    client: &Client,
    supported: bool,
    total: usize,
) -> Option<
    tower_lsp_server::OngoingProgress<tower_lsp_server::Bounded, tower_lsp_server::NotCancellable>,
> {
    if !supported {
        return None;
    }
    let token = ProgressToken::String(format!(
        "neodb-run-{}",
        NEXT_PROGRESS.fetch_add(1, Ordering::Relaxed)
    ));
    client.create_work_done_progress(token.clone()).await.ok()?;
    let message = if total == 1 {
        "1 statement".to_owned()
    } else {
        format!("{total} statements")
    };
    Some(
        client
            .progress(token, "Running SQL")
            .with_percentage(0)
            .with_message(message)
            .begin()
            .await,
    )
}

/// Runs SQL for a document: plans, hands the run to the executor, reports progress
/// and publishes a diagnostic if a statement fails.
async fn run(client: Client, context: Context, negotiated: Arc<Negotiated>, args: RunArgs) {
    let Ok(uri) = Uri::from_str(&args.uri) else {
        client
            .show_message(MessageType::ERROR, format!("Invalid URI: {}", args.uri))
            .await;
        return;
    };
    let Some(document) = context.documents.get(&args.uri) else {
        client
            .show_message(MessageType::ERROR, "The document is not open")
            .await;
        return;
    };
    let Some(connection) = document.connection.clone() else {
        client.show_message(MessageType::ERROR, NOT_BOUND).await;
        return;
    };
    let dialect = match context.executor.dialect(&connection) {
        Ok(dialect) => dialect,
        Err(err) => {
            client.show_message(MessageType::ERROR, err).await;
            return;
        }
    };
    let encoding = *negotiated
        .encoding
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let planned: Vec<PlannedStatement> = match plan(&document.text, dialect, &args, encoding) {
        Ok(planned) => planned,
        Err(err) => {
            client.show_message(MessageType::WARNING, err).await;
            return;
        }
    };
    client
        .publish_diagnostics(uri.clone(), Vec::new(), None)
        .await;
    let total = planned.len();
    let progress =
        begin_progress(&client, negotiated.progress.load(Ordering::Relaxed), total).await;
    let (sink, mut started) = tokio::sync::mpsc::unbounded_channel();
    let request = RunRequest {
        uri: args.uri.clone(),
        path: document.path.clone(),
        connection,
        statements: planned.iter().map(|p| p.sql.clone()).collect(),
    };
    let report = async {
        while let Some(index) = started.recv().await {
            if let Some(progress) = &progress {
                let percentage = u32::try_from(index * 100 / total.max(1)).unwrap_or(100);
                progress
                    .report_with_message(format!("statement {}/{total}", index + 1), percentage)
                    .await;
            }
        }
    };
    let (outcome, ()) = tokio::join!(context.executor.run(request, sink), report);
    let summary = match outcome {
        RunOutcome::Completed => "done".to_owned(),
        RunOutcome::Failed {
            index,
            message,
            position,
        } => {
            if let Some(statement) = planned.get(index) {
                let diagnostic =
                    failure_diagnostic(&document.text, statement, &message, position, encoding);
                client
                    .publish_diagnostics(uri, vec![diagnostic], Some(document.version))
                    .await;
            }
            format!("failed: {message}")
        }
        RunOutcome::Cancelled => "cancelled".to_owned(),
        RunOutcome::Rejected(message) => {
            client.show_message(MessageType::ERROR, &message).await;
            format!("not run: {message}")
        }
    };
    if let Some(progress) = progress {
        progress.finish_with_message(summary).await;
    }
}

/// A code action that runs SQL.
fn run_action(title: &str, args: &RunArgs) -> CodeActionOrCommand {
    CodeActionOrCommand::CodeAction(CodeAction {
        title: title.to_owned(),
        command: Some(Command {
            title: title.to_owned(),
            command: RUN_COMMAND.to_owned(),
            arguments: Some(vec![serde_json::to_value(args).unwrap_or_default()]),
        }),
        ..CodeAction::default()
    })
}

#[allow(clippy::unused_async_trait_impl, clippy::unused_async)] // Handlers are async by protocol.
impl Backend {
    /// Answers `neodb/bufferInfo`; works for documents that are not open, too.
    ///
    /// # Errors
    ///
    /// Never; the signature is what custom LSP methods require.
    pub async fn buffer_info(&self, params: BufferInfoParams) -> Result<BufferInfo> {
        let connection = match self.context.documents.get(params.uri.as_str()) {
            Some(doc) => doc.connection,
            None => path_of(&params.uri).and_then(|p| {
                crate::binding::connection_for(&p, self.context.documents.working_dir())
            }),
        };
        Ok(BufferInfo {
            connection_id: connection.map(|c| c.to_string()),
        })
    }
}

#[allow(clippy::unused_async_trait_impl)] // Handlers are async by protocol.
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let encoding = Encoding::negotiate(
            params
                .capabilities
                .general
                .as_ref()
                .and_then(|g| g.position_encodings.as_deref()),
        );
        *self
            .negotiated
            .encoding
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = encoding;
        let progress = params
            .capabilities
            .window
            .as_ref()
            .and_then(|w| w.work_done_progress)
            .unwrap_or(false);
        self.negotiated.progress.store(progress, Ordering::Relaxed);
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                position_encoding: Some(encoding.kind()),
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
                execute_command_provider: Some(ExecuteCommandOptions {
                    commands: vec![RUN_COMMAND.to_owned(), CANCEL_COMMAND.to_owned()],
                    ..ExecuteCommandOptions::default()
                }),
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
        self.context
            .documents
            .open(doc.uri.as_str(), path_of(&doc.uri), doc.version, doc.text);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        // Full sync: the last change carries the whole text.
        if let Some(change) = params.content_changes.into_iter().last() {
            self.context.documents.change(
                params.text_document.uri.as_str(),
                params.text_document.version,
                change.text,
            );
        }
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        self.context
            .documents
            .close(params.text_document.uri.as_str());
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let uri = params.text_document.uri.as_str().to_owned();
        let bound = self
            .context
            .documents
            .get(&uri)
            .is_some_and(|d| d.connection.is_some());
        if !bound {
            return Ok(None);
        }
        let range = params.range;
        let mut actions = Vec::new();
        if range.start == range.end {
            actions.push(run_action(
                "Run statement",
                &RunArgs {
                    uri: uri.clone(),
                    mode: RunMode::Statement,
                    position: Some(range.start),
                    range: None,
                },
            ));
        } else {
            actions.push(run_action(
                "Run selection",
                &RunArgs {
                    uri: uri.clone(),
                    mode: RunMode::Selection,
                    position: None,
                    range: Some(range),
                },
            ));
        }
        actions.push(run_action(
            "Run file",
            &RunArgs {
                uri,
                mode: RunMode::Buffer,
                position: None,
                range: None,
            },
        ));
        Ok(Some(actions))
    }

    async fn execute_command(&self, params: ExecuteCommandParams) -> Result<Option<LSPAny>> {
        match params.command.as_str() {
            RUN_COMMAND => {
                let args: RunArgs = single_argument(params)?;
                // Runs in the background: the request returns at once, progress and
                // diagnostics follow, and cancelling stays possible meanwhile.
                tokio::spawn(run(
                    self.client.clone(),
                    self.context.clone(),
                    Arc::clone(&self.negotiated),
                    args,
                ));
                Ok(None)
            }
            CANCEL_COMMAND => {
                let args: CancelArgs = single_argument(params)?;
                match self
                    .context
                    .documents
                    .get(&args.uri)
                    .and_then(|d| d.connection)
                {
                    Some(connection) => self.context.executor.cancel(&connection).await,
                    None => {
                        self.client
                            .show_message(MessageType::ERROR, NOT_BOUND)
                            .await;
                    }
                }
                Ok(None)
            }
            other => Err(Error::invalid_params(format!("unknown command {other}"))),
        }
    }
}

/// Builds the LSP service for one client connection.
#[must_use]
pub fn service(context: Context) -> (LspService<Backend>, tower_lsp_server::ClientSocket) {
    LspService::build(move |client| Backend {
        client,
        context: context.clone(),
        negotiated: Arc::default(),
    })
    .custom_method("neodb/bufferInfo", Backend::buffer_info)
    .finish()
}

/// Serves one client over the given streams until it disconnects.
pub async fn serve<I, O>(input: I, output: O, context: Context)
where
    I: tokio::io::AsyncRead + Unpin,
    O: tokio::io::AsyncWrite,
{
    let (service, socket) = service(context);
    tower_lsp_server::Server::new(input, output, socket)
        .serve(service)
        .await;
}
