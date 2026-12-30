//! The Stuff language server. Adapted from Ruff 0.17.7 (see THIRD-PARTY-LICENSES.txt).
//!
//! `stuff server` exchanges LSP messages over stdio. Clients synchronize local
//! `.do` and `.ado` buffers with language ID `stata` through `textDocument/didOpen`,
//! `textDocument/didChange`, and `textDocument/didClose`. The server works on the
//! entire synchronized buffer and never writes to the source file.
//!
//! - `textDocument/formatting` formats the document without applying lint fixes.
//! - `textDocument/codeAction` offers `source.fixAll.stuff` independently of
//!   diagnostics. Clients supporting both action data and deferred edits call
//!   `codeAction/resolve` to obtain the edit. Others receive it immediately.
//! - `workspace/executeCommand` accepts `stuff.applyAutofix` with a single
//!   `{ "uri": ..., "version": ... }` argument and requires `workspace/applyEdit`.
//!
//! Fix All uses the same iterative fixer as `stuff check --fix`. Each request
//! resolves project settings by document path, including `unsafe-fixes` (off by
//! default). The server ignores global CLI overrides. It does not publish
//! diagnostics or provide individual quick fixes.

use anyhow::Result;

mod edit;
mod fix;
mod format;
mod resolve;
mod server;
mod session;

pub use edit::{PositionEncoding, TextDocument};
pub use server::{ConnectionInitializer, Server};

const SOURCE_FIX_ALL_STUFF: lsp_types::CodeActionKind =
    lsp_types::CodeActionKind::new("source.fixAll.stuff");
const APPLY_AUTOFIX: &str = "stuff.applyAutofix";
const FIX_ALL_TITLE: &str = "Stuff: Fix all auto-fixable problems";

/// The client's workspace trust policy. Both backends run in process.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceTrust {
    Trusted,
    Untrusted,
}

/// Serve LSP messages over standard input and output.
///
/// # Errors
/// Returns an error if initialization, the connection or shutdown fails.
pub fn run(workspace_trust: WorkspaceTrust) -> Result<()> {
    let (connection, threads) = ConnectionInitializer::stdio();
    Server::new(connection, workspace_trust)?.run()?;
    threads.join()?;
    Ok(())
}
