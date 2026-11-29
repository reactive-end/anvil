//! Orchestrator/executor agent definitions for Claude Code.
//!
//! Claude Code's model picker rows hold a single model, so the pair lives in two agent files whose
//! frontmatter carries a model and an effort each.

use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::config::orchestrator::{OrchestratorConfig, agy_model, is_tool_name};
use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::antigravity::config::read_json_object;
use crate::sync::write_if_changed;
use crate::templates;

/// Name of the agent that plans, decides, and reviews.
pub const ORCHESTRATOR_AGENT: &str = "anvil-orchestrator";

/// Name of the agent that writes code within a delegated scope.
pub const EXECUTOR_AGENT: &str = "anvil-executor";

const MANAGED_MARKER: &str = "<!-- anvil:managed:agent -->";

/// Writes the orchestrator and executor agents plus the `/orchestrate` skill, returning changed files.
///
/// Files that exist without the managed marker belong to the user and are left untouched.
pub fn sync_agents(repo_root: &Path, config: &OrchestratorConfig) -> Result<Vec<PathBuf>> {
    let claude = repo_root.join(".claude");
    let targets = [
        (claude.join("agents").join("anvil-orchestrator.md"), templates::ORCHESTRATOR_AGENT_MD),
        (claude.join("agents").join("anvil-executor.md"), executor_template(config)),
        (
            claude.join("skills").join("orchestrate").join("SKILL.md"),
            templates::ORCHESTRATE_SKILL_MD,
        ),
    ];
    let mut written = Vec::new();
    for (path, template) in targets {
        let is_user_owned =
            fs::read_to_string(&path).is_ok_and(|existing| !existing.contains(MANAGED_MARKER));
        if !is_user_owned && write_if_changed(&path, &render(template, config))? {
            written.push(path);
        }
    }
    Ok(written)
}

/// Returns the path to the per-user `.claude/settings.local.json`.
pub fn local_settings_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".claude").join("settings.local.json")
}

/// Returns `true` when new sessions in this repository start as the orchestrator.
pub fn is_default_agent(repo_root: &Path) -> bool {
    read_json_object(&local_settings_path(repo_root)).is_ok_and(|settings| {
        settings.get("agent").and_then(Value::as_str) == Some(ORCHESTRATOR_AGENT)
    })
}

/// Makes the orchestrator the default agent of new sessions, or stops doing so.
///
/// Refuses to replace a different `agent` the user configured.
pub fn set_default_agent(repo_root: &Path, enabled: bool) -> Result<bool> {
    let path = local_settings_path(repo_root);
    let mut settings = read_json_object(&path)?;
    let current = settings.get("agent").and_then(Value::as_str);
    if enabled {
        if let Some(other) = current.filter(|name| *name != ORCHESTRATOR_AGENT) {
            bail!("`{}` already sets `agent` to `{other}`", path.display());
        }
        settings.insert("agent".to_owned(), Value::String(ORCHESTRATOR_AGENT.to_owned()));
    } else if current == Some(ORCHESTRATOR_AGENT) {
        settings.remove("agent");
    } else {
        return Ok(false);
    }
    let json = serde_json::to_string_pretty(&Value::Object(settings))
        .context("failed to serialize .claude/settings.local.json")?;
    write_if_changed(&path, &format!("{json}\n"))
}

/// What an executor needs to search, edit, build, test, and read docs; nothing else is loaded,
/// which keeps every executor's starting context small.
const EXECUTOR_TOOLS: &[&str] = &[
    "Read",
    "Edit",
    "Write",
    "NotebookEdit",
    "Grep",
    "Glob",
    "Bash",
    "PowerShell",
    "WebFetch",
    "WebSearch",
    "mcp__anvil__*",
];

/// The default tools plus the valid extra ones from the config, without repeats.
fn executor_tools(config: &OrchestratorConfig) -> String {
    let mut tools: Vec<&str> = EXECUTOR_TOOLS.to_vec();
    let extra = config.executor_tools.iter().map(String::as_str).filter(|t| is_tool_name(t));
    for tool in extra {
        if !tools.contains(&tool) {
            tools.push(tool);
        }
    }
    tools.join(", ")
}

/// An executor on an Antigravity model is a light Claude agent that relays its brief to `agy`.
fn executor_template(config: &OrchestratorConfig) -> &'static str {
    if agy_model(&config.executor.model).is_some() {
        templates::EXECUTOR_AGY_AGENT_MD
    } else {
        templates::EXECUTOR_AGENT_MD
    }
}

fn render(template: &str, config: &OrchestratorConfig) -> String {
    template
        .replace("\r\n", "\n")
        .replace("{{agy_model}}", agy_model(&config.executor.model).unwrap_or_default())
        .replace("{{executor_tools}}", &executor_tools(config))
        .replace("{{orchestrator_model}}", &config.orchestrator.model)
        .replace("{{orchestrator_effort}}", config.orchestrator.effort.as_str())
        .replace("{{executor_model}}", &config.executor.model)
        .replace("{{executor_effort}}", config.executor.effort.as_str())
}

#[cfg(test)]
mod tests {
    use anvil_core::config::orchestrator::EffortLevel;

    use super::*;

    #[test]
    fn executor_tools_add_valid_extras_once_and_drop_the_rest() {
        let config = OrchestratorConfig {
            executor_tools: vec![
                "mcp__godot__*".to_owned(),
                "Read".to_owned(),
                "Bash\nmodel: opus".to_owned(),
                "mcp__x__*__*".to_owned(),
            ],
            ..OrchestratorConfig::default()
        };
        let tools = executor_tools(&config);
        assert!(tools.starts_with("Read, Edit, Write,"));
        assert!(tools.ends_with("mcp__anvil__*, mcp__godot__*"), "{tools}");
        assert_eq!(tools.matches("Read").count(), 1);
        assert!(!tools.contains('\n') && !tools.contains("x__*__*"));
    }

    #[test]
    fn an_antigravity_executor_is_a_haiku_relay_to_agy() {
        let mut config = OrchestratorConfig::default();
        config.executor.model = "agy:gemini-4-neon".to_owned();
        config.executor.effort = EffortLevel::High;
        let relay = render(executor_template(&config), &config);
        assert!(
            relay.contains("model: haiku\n") && relay.contains("tools: Bash, Read\n"),
            "{relay}"
        );
        assert!(relay.contains("anvil agy run --model agy:gemini-4-neon --effort high"), "{relay}");
        assert!(!relay.contains("{{"), "{relay}");
        let claude = render(
            executor_template(&OrchestratorConfig::default()),
            &OrchestratorConfig::default(),
        );
        assert!(
            claude.contains("model: sonnet\n") && !claude.contains("anvil agy run"),
            "{claude}"
        );
    }
}
