//! `anvil brief`: whether the agent keeps its replies to this person brief, in every project. The
//! Claude Code mod's selector and `/anvil-brief` run this too, and the agent runs it when the person
//! asks for brief or normal replies.

use std::path::Path;

use anvil_core::brief_mode;
use anyhow::Result;

use crate::cli::subcmds::BriefSubcmd;

/// Executes `anvil brief <subcommand>`.
pub fn execute(root: &Path, sub: BriefSubcmd) -> Result<()> {
    match sub {
        BriefSubcmd::Status { json } => status(root, json),
        BriefSubcmd::On => switch(true),
        BriefSubcmd::Off => switch(false),
    }
}

fn status(root: &Path, json: bool) -> Result<()> {
    let enabled = brief_mode::is_enabled()?;
    super::print_switch(root, enabled, json, describe(enabled));
    Ok(())
}

fn switch(enabled: bool) -> Result<()> {
    brief_mode::set_enabled(enabled)?;
    println!("{}", describe(enabled));
    Ok(())
}

fn describe(enabled: bool) -> &'static str {
    if enabled {
        "brief replies on: the agent answers first and skips preamble, recaps and closers, in every project"
    } else {
        "brief replies off: the agent replies at its normal length"
    }
}
