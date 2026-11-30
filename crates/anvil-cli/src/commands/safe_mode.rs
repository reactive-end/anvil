//! `anvil safe-mode`: whether the security guard asks before risky commands. The Claude Code mod's
//! padlock and `/anvil-safe` run this too, so a person switches it without going through the agent.

use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_core::safe_mode;
use anyhow::{Result, bail};

use crate::cli::subcmds::SafeModeSubcmd;

/// Executes `anvil safe-mode <subcommand>`.
pub fn execute(root: &Path, sub: SafeModeSubcmd) -> Result<()> {
    match sub {
        SafeModeSubcmd::Status { json } => status(root, json),
        SafeModeSubcmd::On => switch(root, true),
        SafeModeSubcmd::Off => switch(root, false),
    }
}

fn status(root: &Path, json: bool) -> Result<()> {
    let enabled = safe_mode::is_enabled(root);
    if json {
        let report = serde_json::json!({
            "initialized": AnvilConfig::path(root).is_file(),
            "enabled": enabled,
        });
        println!("{report}");
    } else {
        println!("{}", describe(enabled));
    }
    Ok(())
}

fn switch(root: &Path, enabled: bool) -> Result<()> {
    if !AnvilConfig::path(root).is_file() {
        bail!("Anvil is not initialized here; run `anvil init` first");
    }
    safe_mode::set_enabled(root, enabled)?;
    println!("{}", describe(enabled));
    Ok(())
}

fn describe(enabled: bool) -> &'static str {
    if enabled {
        "safe mode on: Anvil asks before risky commands"
    } else {
        "safe mode off: Anvil works without asking; denied commands, secret files and guard changes still need you"
    }
}
