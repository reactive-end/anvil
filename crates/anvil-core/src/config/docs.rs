//! `docs` section of `.harness/config.json`: living documentation in the Open Knowledge Format.

use serde::{Deserialize, Serialize};

/// Language of the text Anvil writes into the docs (section headings, hints, default descriptions,
/// log messages). OKF's machine-read tokens (frontmatter keys, `status` values, `type`,
/// `index.md`/`log.md`, `# Subdirectories`) stay English in every language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocsLanguage {
    #[default]
    En,
    Es,
}

impl DocsLanguage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
        }
    }
}

impl std::str::FromStr for DocsLanguage {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> anyhow::Result<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "en" | "english" => Ok(Self::En),
            "es" | "spanish" | "español" | "espanol" => Ok(Self::Es),
            other => anyhow::bail!("unknown docs language `{other}` (use `en` or `es`)"),
        }
    }
}

/// Settings of `anvil docs` and its hooks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocsConfig {
    /// Project name of the bundle; defaults to the repository folder name (or the subrepo name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Remind the agent to update a concept after it edits a file the concept documents.
    #[serde(default = "on_by_default")]
    pub remind_on_edit: bool,
    /// Tell the agent at `task_done` which concepts to refresh and which changed modules to document.
    #[serde(default = "on_by_default")]
    pub suggest_on_task_done: bool,
    /// Hold `Stop` once when a large change has no up-to-date concept, so the agent writes it.
    /// Off as well while `suggest_on_task_done` is off.
    #[serde(default = "on_by_default")]
    pub require_on_stop: bool,
    /// Language of this repository's docs; unset follows the user's `docs.language`, then English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<DocsLanguage>,
}

impl Default for DocsConfig {
    fn default() -> Self {
        Self {
            project: None,
            remind_on_edit: on_by_default(),
            suggest_on_task_done: on_by_default(),
            require_on_stop: on_by_default(),
            language: None,
        }
    }
}

fn on_by_default() -> bool {
    true
}

/// The user's docs defaults in `~/.anvil/config.json`, for every repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserDocsConfig {
    /// Language of the docs of repositories that do not set their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<DocsLanguage>,
}

impl UserDocsConfig {
    pub fn is_default(&self) -> bool {
        self.language.is_none()
    }
}
