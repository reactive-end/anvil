//! `anvil canary`: plants a made-up secret and reports whether it turned up in the agent's calls.

use std::path::Path;

use anvil_core::canary::{self, Canary};
use anyhow::Result;

use crate::cli::subcmds::CanarySubcmd;

/// Executes `anvil canary <plant|status|remove>`.
pub fn execute(root: &Path, sub: CanarySubcmd) -> Result<()> {
    match sub {
        CanarySubcmd::Plant { file } => {
            let planted = canary::plant(root, file.as_deref().unwrap_or(canary::DEFAULT_FILE))?;
            println!(
                "planted a made-up secret in {} (ignored by Git); a call that carries it is refused",
                planted.file
            );
        }
        CanarySubcmd::Status => status(root),
        CanarySubcmd::Remove => match canary::remove(root)? {
            Some(removed) => println!("removed the canary of {}", removed.file),
            None => println!("no canary is planted"),
        },
    }
    Ok(())
}

fn status(root: &Path) {
    let Some(planted) = Canary::load(root) else {
        println!("no canary is planted (`anvil canary plant`)");
        return;
    };
    let gone = if root.join(&planted.file).is_file() { "" } else { " (the file is gone)" };
    println!("planted in {}{gone} since {}", planted.file, planted.planted_at);
    let alerts = canary::alerts(root);
    if alerts.is_empty() {
        println!("never seen in a call or a result");
    }
    for alert in alerts.iter().rev().take(10) {
        println!("{} seen in a {} of {}", alert.at, alert.seen_in, alert.tool);
    }
}
