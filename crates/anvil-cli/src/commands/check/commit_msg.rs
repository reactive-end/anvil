//! `anvil check --commit-msg <file>`: the `commit-msg` git hook. Says nothing when the message
//! accounts for the files the commit removes.

use std::fs;
use std::path::Path;

use anvil_core::commit_intent::{Staging, clean_message, pending_removal, unexplained};
use anvil_core::config::AnvilConfig;
use anyhow::{Context, Result};

use crate::commands::ExitCodeError;

/// Fails when the staged change removes files the message in `message_file` does not mention.
pub fn execute(root: &Path, message_file: &Path) -> Result<()> {
    let config = AnvilConfig::load_or_default(root)?.commit_intent;
    if !config.enabled {
        return Ok(());
    }
    let raw = fs::read(message_file)
        .with_context(|| format!("failed to read {}", message_file.display()))?;
    let message = clean_message(&String::from_utf8_lossy(&raw));
    let removal = pending_removal(root, Staging::Index)?;
    match unexplained(&removal, &message, &config) {
        Some(finding) => Err(ExitCodeError::with_message(1, finding).into()),
        None => Ok(()),
    }
}
