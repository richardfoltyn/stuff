//! The Stuff language server. Adapted from Ruff 0.17.7 (see THIRD-PARTY-LICENSES.txt).
//!
//! `stuff server` exchanges LSP messages over stdio. Clients synchronize local
//! `.do` and `.ado` buffers with language ID `stata` through `textDocument/didOpen`,
//! `textDocument/didChange`, and `textDocument/didClose`. The only editing request
//! is `textDocument/formatting`. It formats the entire buffer, returns at most
//! one edit spanning the changed lines, and never writes to the source file.
//!
//! Each request resolves project settings by document path. The server ignores
//! global CLI configuration overrides and always uses the built-in formatter.

use anyhow::Result;

mod edit;
mod format;
mod resolve;
mod server;
mod session;

pub use edit::{PositionEncoding, TextDocument};
pub use server::{ConnectionInitializer, Server};

/// The client's workspace trust policy. Only in-process formatting is supported.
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
