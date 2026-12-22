//! `anvil loop`: unattended agent loops with a stop condition, budgets, a kill switch and a trace.

mod runner;

use std::path::Path;

use anvil_core::loops::{self, LoopEnd, LoopSpec};
use anyhow::{Result, bail};

use crate::cli::subcmds::LoopSubcmd;
use crate::commands::ExitCodeError;

/// Executes `anvil loop <init|run|stop|status|list>`.
pub fn execute(root: &Path, sub: LoopSubcmd) -> Result<()> {
    match sub {
        LoopSubcmd::Init {
            name,
            goal,
            done_when,
            agent,
            verifier,
            max_iterations,
            max_minutes,
            max_cost,
        } => {
            let agent = match loops::agent_preset(&agent) {
                Some(preset) => preset,
                None => bail!(
                    "unknown agent `{agent}`: use claude or codex, or edit the spec's `agent` list"
                ),
            };
            let spec = LoopSpec {
                goal,
                agent,
                done_when,
                verifier,
                instructions: None,
                max_iterations,
                max_minutes,
                max_cost_usd: max_cost,
                max_tokens: None,
                same_failure_limit: 3,
            };
            let path = loops::save(root, &name, &spec)?;
            println!("wrote {}; start it with `anvil loop run {name}`", path.display());
        }
        LoopSubcmd::Run { name } => return cmd_run(root, &name),
        LoopSubcmd::Stop { name } => {
            loops::validate_name(&name)?;
            let stop = loops::stop_file(root, &name);
            if let Some(dir) = stop.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&stop, b"stop\n")?;
            println!("loop `{name}` stops at its next check (the running agent is ended)");
        }
        LoopSubcmd::Status { name } => cmd_status(root, &name)?,
        LoopSubcmd::List => {
            let names = loops::list(root);
            if names.is_empty() {
                println!("no loops (create one with `anvil loop init`)");
            }
            for name in names {
                println!("{name}");
            }
        }
    }
    Ok(())
}

/// Runs the loop and writes its report; a halt exits 2 so a scheduler sees it.
fn cmd_run(root: &Path, name: &str) -> Result<()> {
    let spec = loops::load(root, name)?;
    let summary = runner::run(root, name, &spec)?;
    let report = format!(
        "# Loop `{name}`\n\n- Result: {} ({})\n- Iterations: {}\n- Cost: ${:.2}\n- Tokens: {}\n- Trace: `.harness/.state/loops/{name}/trace.jsonl`\n{}{}",
        summary.end.as_str(),
        summary.detail,
        summary.iterations,
        summary.cost_usd,
        summary.tokens,
        notes(&summary.notes),
        next_step(summary.end, name)
    );
    let _ = std::fs::write(loops::state_dir(root, name).join("report.md"), &report);
    println!("{report}");
    if summary.end == LoopEnd::Done {
        return Ok(());
    }
    Err(ExitCodeError::with_message(2, format!("loop `{name}` halted: {}", summary.detail)).into())
}

/// The problems the agent reported, which a passing check does not show.
fn notes(reported: &[String]) -> String {
    if reported.is_empty() {
        return String::new();
    }
    format!("\nReported by the agent:\n- {}\n", reported.join("\n- "))
}

/// What the person should do after the loop ended this way.
fn next_step(end: LoopEnd, name: &str) -> String {
    let step = match end {
        LoopEnd::Done => "Review the changes (`git diff`) before committing them.".to_owned(),
        LoopEnd::Stopped => format!("Resume with `anvil loop run {name}` when ready."),
        LoopEnd::Budget => "Review the trace; raise the budget in the spec only if the iterations were making progress.".to_owned(),
        LoopEnd::Stuck | LoopEnd::NoProgress => "The agent is not converging: read the last iteration log and give it a narrower goal or fix the blocker yourself.".to_owned(),
        LoopEnd::Blocked => format!("Clear what blocks the agent, then run `anvil loop run {name}` again."),
        LoopEnd::AgentFailed => "The agent did not run properly: check its command in the spec and the iteration logs.".to_owned(),
    };
    format!("\nNext: {step}\n")
}

fn cmd_status(root: &Path, name: &str) -> Result<()> {
    loops::validate_name(name)?;
    let trace = loops::trace(root, name);
    if trace.is_empty() {
        println!("loop `{name}` has no recorded run");
        return Ok(());
    }
    for entry in &trace {
        println!(
            "#{} agent_exit={} changed={} check_exit={} verifier_exit={} cost={} tokens={} {}ms",
            entry.iteration,
            entry.agent_exit,
            entry.changed.map_or("?".to_owned(), |c| c.to_string()),
            entry.done_when_exit,
            entry.verifier_exit.map_or("-".to_owned(), |code| code.to_string()),
            entry.cost_usd.map_or("-".to_owned(), |c| format!("${c:.2}")),
            entry.tokens.map_or("-".to_owned(), |t| t.to_string()),
            entry.duration_ms
        );
    }
    if let Ok(report) = std::fs::read_to_string(loops::state_dir(root, name).join("report.md")) {
        println!("\n{report}");
    }
    Ok(())
}
