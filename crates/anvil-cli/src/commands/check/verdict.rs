//! The verdict of `anvil check`: failed, not verified, or passed.

use anyhow::Result;

use super::tier1::Tier1Outcome;
use crate::commands::ExitCodeError;
use crate::ui;

/// Prints a pass, or returns the error that ends the command. A change that a tool of the project could not look at is not a pass: saying
/// so would tell the agent, or an unattended loop, that broken code works.
pub(super) fn judge(tier0_errors: usize, tier1: &Tier1Outcome, tier2_failed: bool) -> Result<()> {
    let tier1_failed = tier1.failed;
    if tier0_errors > 0 || tier1_failed || tier2_failed {
        return Err(ExitCodeError::with_message(
            1,
            format!("anvil check failed (tier0_errors={tier0_errors}, tier1_failed={tier1_failed}, tier2_failed={tier2_failed})"),
        )
        .into());
    }
    if !tier1.missing.is_empty() {
        return Err(ExitCodeError::with_message(
            1,
            format!(
                "anvil check: NOT VERIFIED, nothing failed but these tools of the project could not run: {}. \
                 Install them and check again; `--allow-unverified` accepts the change without them",
                tier1.missing.join(", ")
            ),
        )
        .into());
    }
    if ui::colors_enabled() {
        println!();
    }
    println!("{}", ui::green("✓ anvil check: PASS"));
    if !tier1.verified {
        println!(
            "  {}",
            ui::yellow(
                "Tier 0 rules only: no typechecker or test of this project covers the change"
            )
        );
    }
    Ok(())
}
