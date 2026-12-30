use crate::args::ConfigArguments;
use anyhow::Result;
use std::path::Path;
use stuff_workspace::{
    configuration::Configuration,
    resolver::{
        ConfigurationOrigin, Project, RootProject, StuffDiscoveryStrategy, resolve_root_settings,
    },
};

/// Resolve configuration for the invocation and any virtual stdin path.
///
/// # Errors
/// Returns an error if the working directory or configuration is inaccessible or invalid.
pub fn resolve(args: &ConfigArguments, stdin_filename: Option<&Path>) -> Result<RootProject> {
    let root = if args.isolated || args.config_file.is_some() {
        let project = if let Some(path) = &args.config_file {
            resolve_root_settings(path, args, ConfigurationOrigin::UserSpecified)?
        } else {
            Project::resolve(Configuration::default(), &std::env::current_dir()?, args)?
        };
        RootProject {
            strategy: StuffDiscoveryStrategy::Fixed,
            project,
        }
    } else {
        RootProject::discover(stdin_filename, args)?
    };
    if args.log_level == stuff_linter::logging::LogLevel::Verbose {
        if let Some(path) = root.project.config_path() {
            eprintln!("DEBUG Using configuration file {}", path.display());
        } else if args.isolated {
            eprintln!("DEBUG Isolated mode, ignoring configuration files");
        } else {
            eprintln!("DEBUG Using default configuration");
        }
    }
    Ok(root)
}
