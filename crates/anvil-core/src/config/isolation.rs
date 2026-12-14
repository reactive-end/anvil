//! `isolation` section of `.harness/config.json`: how strictly the agent is kept inside its own
//! repository (the `PreToolUse` isolation guard and the global memory filter).

use serde::{Deserialize, Serialize};

/// What happens to a tool call that reaches outside the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IsolationMode {
    /// Ask the user (refused instead while safe mode is off, since Anvil then never asks).
    #[default]
    Ask,
    /// Always refuse.
    Deny,
    /// Do not check.
    Off,
}

impl IsolationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Deny => "deny",
            Self::Off => "off",
        }
    }
}

/// Repository isolation settings. Only the user edits them: `.harness/config.json` is protected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsolationConfig {
    #[serde(default)]
    pub mode: IsolationMode,
    /// Extra folders the agent may read and write: absolute, `~/...`, or relative to the repository.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<String>,
}

impl IsolationConfig {
    /// `true` when nothing was changed, so the section is left out of the saved file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
