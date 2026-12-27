use crate::args::ConfigArguments;
use anyhow::Result;
use std::path::Path;
use stuff_workspace::{
    configuration::Configuration,
    resolver::{
        ConfigurationOrigin, Project, RootProject, StuffDiscoveryStrategy, resolve_root_settings,
    },
    stuff_toml::find_settings_toml,
};

/// Resolve configuration for the invocation and any virtual stdin path.
///
/// # Errors
/// Returns an error if the working directory or configuration is inaccessible or invalid.
pub fn resolve(args: &ConfigArguments, stdin_filename: Option<&Path>) -> Result<RootProject> {
    let cwd = std::env::current_dir()?;
    let fixed = args.isolated || args.config_file.is_some();
    let strategy = if fixed {
        StuffDiscoveryStrategy::Fixed
    } else {
        StuffDiscoveryStrategy::Hierarchical
    };
    let project = if let Some(path) = &args.config_file {
        resolve_root_settings(path, args, ConfigurationOrigin::UserSpecified)?
    } else if !args.isolated
        && let Some(path) = find_settings_toml(&stdin_filename.map_or_else(
            || cwd.clone(),
            |path| stuff_linter::fs::normalize_path(&cwd.join(path)),
        ))
    {
        resolve_root_settings(&path, args, ConfigurationOrigin::Ancestor)?
    } else {
        Project::resolve(Configuration::default(), &cwd, args)?
    };
    if args.log_level == stuff_linter::logging::LogLevel::Verbose {
        if let Some(path) = project.config_path() {
            eprintln!("DEBUG Using configuration file {}", path.display());
        } else if args.isolated {
            eprintln!("DEBUG Isolated mode, ignoring configuration files");
        } else {
            eprintln!("DEBUG Using default configuration");
        }
    }
    Ok(RootProject { strategy, project })
}
