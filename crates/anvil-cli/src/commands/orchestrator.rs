//! `anvil orchestrator`: pair a planning model with an execution model for Claude Code.

mod tools;

use std::path::Path;

use anvil_adapters::claude_code::agents;
use anvil_adapters::sync;
use anvil_core::config::orchestrator::{
    EffortLevel, OrchestratorConfig, RoleModel, agy_model, validate_model,
};
use anvil_core::config::{AdapterTarget, AnvilConfig};
use anvil_core::orchestrator_mode;
use anyhow::Result;

use crate::cli::subcmds::OrchestratorSubcmd;
use crate::commands::ExitCodeError;
use crate::commands::agy::available_families;
use crate::ui;
use crate::ui::prompt::{self, PromptOutcome, SelectOption};

const MODEL_CHOICES: &[(&str, &str)] = &[
    ("fable", "latest Fable: most capable"),
    ("opus", "latest Opus: strong planning and review"),
    ("sonnet", "latest Sonnet: balanced"),
    ("haiku", "latest Haiku: fastest and cheapest"),
];

/// Executes `anvil orchestrator <subcommand>`.
pub fn execute(root: &Path, sub: OrchestratorSubcmd) -> Result<()> {
    match sub {
        OrchestratorSubcmd::Setup { model, effort, executor_model, executor_effort } => cmd_setup(
            root,
            [model.as_deref(), effort.as_deref()],
            [executor_model.as_deref(), executor_effort.as_deref()],
        ),
        OrchestratorSubcmd::Status { json } => cmd_status(root, json),
        OrchestratorSubcmd::On { default_agent } => cmd_on(root, default_agent),
        OrchestratorSubcmd::Off => cmd_off(root),
        OrchestratorSubcmd::Tools { add, remove, list } => {
            tools::execute(root, &tools::ToolsArgs { add, remove, list })
        }
    }
}

fn cmd_setup(
    root: &Path,
    orchestrator: [Option<&str>; 2],
    executor: [Option<&str>; 2],
) -> Result<()> {
    let mut config = AnvilConfig::load(root)?;
    let current = config.orchestrator.clone().unwrap_or_default();
    if orchestrator.iter().chain(executor.iter()).all(Option::is_none)
        && !prompt::is_interactive_tui()
    {
        println!(
            "note: no terminal to pick from, so the configured models stay; pass --model, --effort, --executor-model, and --executor-effort to change them"
        );
    }
    let next = OrchestratorConfig {
        orchestrator: resolve_role("Orchestrator", orchestrator, &current.orchestrator, false)?,
        executor: resolve_role("Executor", executor, &current.executor, true)?,
        executor_tools: current.executor_tools.clone(),
    };
    config.orchestrator = Some(next.clone());
    config.save(root)?;
    for path in agents::sync_agents(root, &next)? {
        println!("wrote {}", path.display());
    }
    wire_for(root, &next)?;
    print_pair(&next);
    println!(
        "Use it: type `/orchestrate <task>` in any Claude Code session (terminal, VS Code, or the desktop app), or start one in a terminal with `claude --agent {}`. `anvil orchestrator on` makes Anvil enforce the roles.",
        agents::ORCHESTRATOR_AGENT
    );
    Ok(())
}

/// Orchestrator mode runs in Claude Code, and an `agy:` executor in Antigravity: an adapter the pair
/// needs and this repository lacks is wired (adapters become `all`), since without Claude Code's
/// hooks and MCP server nothing enforces the roles and executors have no Anvil tools. Either way
/// the generated agents join the `.gitignore` block of local files.
fn wire_for(root: &Path, pair: &OrchestratorConfig) -> Result<()> {
    let adapters = AnvilConfig::load_or_default(root)?.adapters;
    let needs_agy = agy_model(&pair.executor.model).is_some();
    let missing: Vec<&str> = [
        (!adapters.includes_claude()).then_some("Claude Code"),
        (needs_agy && !adapters.includes_antigravity()).then_some("Antigravity (agy executor)"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let notes = if missing.is_empty() {
        sync::refresh_local_files(root)?
    } else {
        let report = sync::sync_repo_with_adapter(root, Some(AdapterTarget::All))?;
        println!(
            "note: wired {} for orchestrator mode (adapters: all, {} file(s) written); commit the shared ones",
            missing.join(" and "),
            report.written_files.len()
        );
        report.notes
    };
    for note in notes {
        println!("note: {note}");
    }
    Ok(())
}

fn cmd_status(root: &Path, json: bool) -> Result<()> {
    let configured = AnvilConfig::load_or_default(root)?.orchestrator;
    let enabled = orchestrator_mode::is_enabled(root);
    if json {
        let pair = configured.clone().unwrap_or_default();
        let report = serde_json::json!({
            "initialized": AnvilConfig::path(root).is_file(),
            "configured": configured.is_some(),
            "enabled": enabled,
            "orchestrator": pair.orchestrator,
            "executor": pair.executor,
        });
        println!("{report}");
        return Ok(());
    }
    let Some(pair) = configured else {
        println!("orchestrator: not configured (run `anvil orchestrator setup`)");
        return Ok(());
    };
    print_pair(&pair);
    ui::print_kv("mode:", if enabled { "on" } else { "off" });
    let state = if agents::is_default_agent(root) { "on" } else { "off" };
    ui::print_kv("default_agent:", state);
    Ok(())
}

fn cmd_on(root: &Path, default_agent: bool) -> Result<()> {
    let mut config = AnvilConfig::load(root)?;
    let pair = config.orchestrator.clone().unwrap_or_default();
    if config.orchestrator.is_none() {
        config.orchestrator = Some(pair.clone());
        config.save(root)?;
    }
    agents::sync_agents(root, &pair)?;
    if default_agent {
        agents::set_default_agent(root, true)?;
    }
    wire_for(root, &pair)?;
    orchestrator_mode::set_enabled(root, true)?;
    print_pair(&pair);
    println!(
        "orchestrator mode on: the main thread only judges; `anvil-executor` writes within its SCOPE"
    );
    if default_agent {
        println!(
            "new sessions start as `{}`; where a host does not, type `/orchestrate <task>`",
            agents::ORCHESTRATOR_AGENT
        );
    }
    Ok(())
}

fn cmd_off(root: &Path) -> Result<()> {
    agents::set_default_agent(root, false)?;
    orchestrator_mode::set_enabled(root, false)?;
    println!("orchestrator mode off");
    Ok(())
}

fn print_pair(pair: &OrchestratorConfig) {
    for (label, role) in [("orchestrator:", &pair.orchestrator), ("executor:", &pair.executor)] {
        ui::print_kv(label, &format!("{} ({} effort)", role.model, role.effort.as_str()));
    }
}

/// The executor may run on an Antigravity model (`agy:<id>`); the orchestrator is the Claude
/// session itself, so it may not.
fn resolve_role(
    label: &str,
    flags: [Option<&str>; 2],
    current: &RoleModel,
    allow_agy: bool,
) -> Result<RoleModel> {
    let [model, effort] = flags;
    let interactive = model.is_none() && effort.is_none() && prompt::is_interactive_tui();
    let model = match model {
        Some(raw) => validate_model(raw)?,
        None if interactive => pick_model(label, &current.model, allow_agy)?,
        None => current.model.clone(),
    };
    if !allow_agy && agy_model(&model).is_some() {
        anyhow::bail!("the {label} runs in Claude Code: `{model}` can only be the executor");
    }
    let effort = match effort {
        Some(raw) => EffortLevel::parse(raw)?,
        None if interactive => choose_effort(label, &model, current.effort)?,
        None => current.effort,
    };
    Ok(RoleModel { model, effort })
}

/// Claude Code models, then (for the executor, when `agy` is installed) the Antigravity ones.
fn pick_model(label: &str, current: &str, with_agy: bool) -> Result<String> {
    let mut choices: Vec<(String, String)> =
        MODEL_CHOICES.iter().map(|(name, hint)| ((*name).to_owned(), (*hint).to_owned())).collect();
    if with_agy {
        choices.extend(
            available_families()
                .into_iter()
                .map(|f| (f.executor_value(), format!("{} · agy", f.label))),
        );
    }
    if !choices.iter().any(|(name, _)| name == current) {
        choices.push((current.to_owned(), "current".to_owned()));
    }
    let options: Vec<SelectOption> =
        choices.iter().map(|(name, hint)| SelectOption::new(name, hint)).collect();
    let default_idx = choices.iter().position(|(name, _)| name == current).unwrap_or(0);
    let idx = pick(&format!("{label} model"), &options, default_idx)?;
    Ok(choices[idx].0.clone())
}

/// The levels the picked model takes: an Antigravity family's own, every level otherwise.
fn allowed_efforts(model: &str) -> Vec<EffortLevel> {
    let family =
        agy_model(model).and_then(|id| available_families().into_iter().find(|f| f.id == id));
    family.map_or_else(|| EffortLevel::ALL.to_vec(), |f| f.efforts)
}

/// Asks for an effort among the model's levels; a model with none keeps the current one.
fn choose_effort(label: &str, model: &str, current: EffortLevel) -> Result<EffortLevel> {
    let allowed = allowed_efforts(model);
    if allowed.is_empty() {
        return Ok(current);
    }
    pick_effort(label, current, &allowed)
}

fn pick_effort(label: &str, current: EffortLevel, allowed: &[EffortLevel]) -> Result<EffortLevel> {
    let options: Vec<SelectOption> =
        allowed.iter().map(|level| SelectOption::new(level.as_str(), "")).collect();
    let default_idx = [current, EffortLevel::High]
        .iter()
        .find_map(|wanted| allowed.iter().position(|l| l == wanted))
        .unwrap_or(0);
    Ok(allowed[pick(&format!("{label} effort"), &options, default_idx)?])
}

fn pick(title: &str, options: &[SelectOption], default_idx: usize) -> Result<usize> {
    match prompt::select(title, title, None, options, default_idx)? {
        PromptOutcome::Confirmed(idx) => Ok(idx),
        PromptOutcome::Cancelled => Err(ExitCodeError::silent(130).into()),
    }
}
