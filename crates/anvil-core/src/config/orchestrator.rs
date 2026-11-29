//! Orchestrator/executor model pair configuration.

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

const MODEL_ALIASES: &[&str] = &["fable", "opus", "sonnet", "haiku", "inherit"];

/// Reasoning effort level accepted by Claude Code agent definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffortLevel {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl EffortLevel {
    /// Every level from cheapest to most thorough.
    pub const ALL: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max];

    /// Returns the frontmatter spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }

    /// Parses a level name.
    pub fn parse(raw: &str) -> Result<Self> {
        let name = raw.trim().to_ascii_lowercase();
        match Self::ALL.into_iter().find(|level| level.as_str() == name) {
            Some(level) => Ok(level),
            None => bail!("unsupported effort `{raw}` (use low, medium, high, xhigh, or max)"),
        }
    }
}

/// Model and effort assigned to one role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleModel {
    pub model: String,
    pub effort: EffortLevel,
}

/// Pairs a strong planning model with a cheaper execution model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrchestratorConfig {
    pub orchestrator: RoleModel,
    pub executor: RoleModel,
    /// Tools the executor gets besides its default set, such as `mcp__godot__*`; invalid names are dropped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub executor_tools: Vec<String>,
}

impl Default for OrchestratorConfig {
    fn default() -> Self {
        Self {
            orchestrator: RoleModel { model: "opus".to_owned(), effort: EffortLevel::High },
            executor: RoleModel { model: "sonnet".to_owned(), effort: EffortLevel::Medium },
            executor_tools: Vec::new(),
        }
    }
}

/// Prefix of an executor model served by the Antigravity CLI (`agy`) instead of Claude Code.
pub const AGY_PREFIX: &str = "agy:";

/// The `agy` model id when `model` names an Antigravity model (`agy:<id>`).
pub fn agy_model(model: &str) -> Option<&str> {
    model.strip_prefix(AGY_PREFIX).filter(|id| is_agy_model_id(id))
}

/// An `agy models` id: letters, digits, `-`, `.`, `_`, so it can sit in YAML and on a command line.
pub fn is_agy_model_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
}

/// Accepts Claude Code aliases, full `claude-*` model IDs, and Antigravity models (`agy:<id>`);
/// rejects anything that could break out of the generated YAML frontmatter.
pub fn validate_model(raw: &str) -> Result<String> {
    let name = raw.trim();
    let is_full_id = name.starts_with("claude-")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '[' | ']'));
    if MODEL_ALIASES.contains(&name) || is_full_id || agy_model(name).is_some() {
        return Ok(name.to_owned());
    }
    bail!(
        "unsupported model `{raw}` (use {}, a full `claude-*` ID, or `agy:<id>` from `anvil agy models`)",
        MODEL_ALIASES.join(", ")
    )
}

/// `true` for a Claude Code tool name or MCP pattern (`Read`, `mcp__server__tool`, `mcp__server__*`),
/// so nothing else can reach an agent's frontmatter.
pub fn is_tool_name(raw: &str) -> bool {
    let body = raw.strip_suffix("__*").unwrap_or(raw);
    let mut chars = body.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antigravity_models_are_accepted_only_with_safe_ids() {
        assert_eq!(validate_model("agy:gemini-4-neon-high").unwrap(), "agy:gemini-4-neon-high");
        assert_eq!(agy_model("agy:gemini-3.8-flash-low"), Some("gemini-3.8-flash-low"));
        assert_eq!(agy_model("sonnet"), None);
        for bad in ["agy:", "agy:gemini 4", "agy:x\nmodel: opus", "agy:a;rm"] {
            assert!(validate_model(bad).is_err(), "{bad:?}");
            assert_eq!(agy_model(bad), None, "{bad:?}");
        }
        assert!(validate_model("opus").is_ok() && validate_model("claude-opus-5-5").is_ok());
    }
}
