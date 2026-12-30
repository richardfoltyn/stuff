mod api;
mod connection;
mod main_loop;

use anyhow::Result;
use lsp_server::{Connection, Outgoing, ReqQueue};
use lsp_types::{
    ClientCapabilities, CodeActionOptions, ExecuteCommandOptions, LspRequestMethod,
    ServerCapabilities, TextDocumentSyncKind, TextDocumentSyncOptions,
};

use crate::session::{ResolvedClientCapabilities, Session};
use crate::{APPLY_AUTOFIX, PositionEncoding, SOURCE_FIX_ALL_STUFF, WorkspaceTrust};

pub use connection::ConnectionInitializer;

pub struct Server {
    connection: Connection,
    outgoing: Outgoing<LspRequestMethod<'static>>,
    session: Session,
    dynamic_formatting: bool,
    shutdown_requested: bool,
}

impl Server {
    /// Complete the initialize/initialized handshake.
    ///
    /// # Errors
    /// Returns an error if the transport or handshake fails.
    pub fn new(
        connection: ConnectionInitializer,
        _workspace_trust: WorkspaceTrust,
    ) -> Result<Self> {
        let (id, params) = connection.initialize_start()?;
        let encoding = Self::find_best_position_encoding(&params.capabilities);
        let dynamic_formatting = params
            .capabilities
            .text_document
            .as_ref()
            .and_then(|cap| cap.formatting)
            .and_then(|format| format.dynamic_registration)
            .unwrap_or_default();
        let capabilities = ServerCapabilities {
            position_encoding: Some(encoding.into()),
            text_document_sync: Some(
                TextDocumentSyncOptions {
                    open_close: Some(true),
                    change: Some(TextDocumentSyncKind::Incremental),
                    ..Default::default()
                }
                .into(),
            ),
            document_formatting_provider: (!dynamic_formatting).then(|| true.into()),
            code_action_provider: Some(
                CodeActionOptions {
                    code_action_kinds: Some(vec![SOURCE_FIX_ALL_STUFF]),
                    resolve_provider: Some(true),
                    ..Default::default()
                }
                .into(),
            ),
            execute_command_provider: Some(ExecuteCommandOptions {
                commands: vec![APPLY_AUTOFIX.into()],
                ..Default::default()
            }),
            ..Default::default()
        };
        let connection =
            connection.initialize_finish(id, &capabilities, "stuff", env!("CARGO_PKG_VERSION"))?;
        // Both policies currently use the same built-in backend. A client
        // cannot enable external commands via initialization options.
        Ok(Self {
            connection,
            outgoing: ReqQueue::<(), _>::default().outgoing,
            session: Session::new(
                encoding,
                ResolvedClientCapabilities::new(&params.capabilities),
            ),
            dynamic_formatting,
            shutdown_requested: false,
        })
    }

    fn find_best_position_encoding(capabilities: &ClientCapabilities) -> PositionEncoding {
        capabilities
            .general
            .as_ref()
            .and_then(|general| general.position_encodings.as_ref())
            .into_iter()
            .flatten()
            .filter_map(|kind| PositionEncoding::try_from(kind).ok())
            .max()
            .unwrap_or_default()
    }

    /// Process client messages until the exit notification.
    ///
    /// # Errors
    /// Returns an error if the connection closes without a clean shutdown.
    pub fn run(mut self) -> Result<()> {
        self.main_loop()
    }
}
