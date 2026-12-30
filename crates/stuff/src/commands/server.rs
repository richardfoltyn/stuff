use crate::ExitStatus;
use anyhow::Result;
use stuff_server::WorkspaceTrust;

pub(crate) fn run_server(workspace_trust: WorkspaceTrust) -> Result<ExitStatus> {
    stuff_server::run(workspace_trust)?;
    Ok(ExitStatus::Success)
}
