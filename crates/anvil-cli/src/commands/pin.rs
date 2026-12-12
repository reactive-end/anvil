//! `anvil pin`: constraints the person pins for this repository, put back into every new or
//! compacted session by the `SessionStart` hook.

use std::path::Path;

use anvil_core::pins;
use anyhow::Result;

use crate::cli::subcmds::PinSubcmd;

/// Executes `anvil pin <add|list|remove>`.
pub fn execute(root: &Path, sub: PinSubcmd) -> Result<()> {
    match sub {
        PinSubcmd::Add { text } => {
            let n = pins::add(root, &text.join(" "))?;
            println!("pinned #{n}; new and compacted sessions will hear it");
        }
        PinSubcmd::List => {
            let all = pins::list(root);
            if all.is_empty() {
                println!("no pins");
            }
            for (i, pin) in all.iter().enumerate() {
                println!("{}. {}", i + 1, pin.text);
            }
        }
        PinSubcmd::Remove { n, all } => {
            let removed = pins::remove(root, if all { None } else { n })?;
            println!("removed {removed} pin(s)");
        }
    }
    Ok(())
}
