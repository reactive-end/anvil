//! `anvil agy`: Antigravity (`agy` CLI) models as executors. `models` lists what `agy` offers
//! (Claude, GPT-OSS and agy's own `gemini-pro-orchestrator` left out: Claude Code runs Claude),
//! `run` hands a brief to one of them in this repository and reports what it changed against the
//! brief's `SCOPE:`.

mod changes;
mod hooks;
mod models;
mod run;

use std::path::Path;

use anyhow::Result;

use crate::cli::subcmds::AgySubcmd;

pub use models::available_families;

/// Executes `anvil agy <subcommand>`.
pub fn execute(root: &Path, sub: AgySubcmd) -> Result<()> {
    match sub {
        AgySubcmd::Models { json, refresh } => models::print(json, refresh),
        AgySubcmd::Run { model, effort, brief, conversation, mode, timeout, detach, json, job } => {
            run::execute(
                root,
                &run::RunArgs {
                    model,
                    effort,
                    brief,
                    conversation,
                    mode,
                    timeout,
                    detach,
                    json,
                    job,
                },
            )
        }
        AgySubcmd::Result { job, wait, json } => run::result(root, &job, wait, json),
    }
}
