//! Whether Anvil files the defects agents report about it as GitHub issues (`anvil issue`).

use serde::{Deserialize, Serialize};

/// What happens to a defect an agent reports with `issue_report`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueMode {
    /// Filed on the issue repository when the agent's turn ends. Opt-in: that repository is public.
    Auto,
    /// Queued; the next session lists it and `anvil issue send` files it (default).
    #[default]
    Confirm,
    /// Not recorded at all.
    Off,
}

impl IssueMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Confirm => "confirm",
            Self::Off => "off",
        }
    }
}

impl std::str::FromStr for IssueMode {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> anyhow::Result<Self> {
        match text {
            "auto" => Ok(Self::Auto),
            "confirm" => Ok(Self::Confirm),
            "off" => Ok(Self::Off),
            other => anyhow::bail!("unknown issue mode `{other}` (auto, confirm, off)"),
        }
    }
}

/// Repository the reports are filed on.
pub const DEFAULT_ISSUE_REPO: &str = "reactive-end/anvil";
/// Most issues (or comments on existing ones) filed in 24 hours.
pub const DEFAULT_MAX_PER_DAY: u32 = 5;

/// Settings of the auto-issue feature, in `~/.anvil/config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuesConfig {
    #[serde(default)]
    pub mode: IssueMode,
    #[serde(default = "default_max_per_day")]
    pub max_per_day: u32,
    /// `owner/name` to file on instead of Anvil's own repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
}

impl Default for IssuesConfig {
    fn default() -> Self {
        Self { mode: IssueMode::default(), max_per_day: DEFAULT_MAX_PER_DAY, repo: None }
    }
}

impl IssuesConfig {
    /// `true` when nothing was changed, so the section is left out of the saved file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The repository issues are filed on.
    pub fn repo(&self) -> &str {
        self.repo.as_deref().unwrap_or(DEFAULT_ISSUE_REPO)
    }
}

fn default_max_per_day() -> u32 {
    DEFAULT_MAX_PER_DAY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_wait_for_the_user_by_default() {
        let cfg: IssuesConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.mode, IssueMode::Confirm);
        assert_eq!(cfg.max_per_day, DEFAULT_MAX_PER_DAY);
        assert_eq!(cfg.repo(), "reactive-end/anvil");
        assert!(cfg.is_default());
        let cfg: IssuesConfig = serde_json::from_str(r#"{"mode":"auto"}"#).unwrap();
        assert_eq!(cfg.mode, IssueMode::Auto);
        assert!(!cfg.is_default(), "a chosen `auto` is written to the file");
        assert!("sometimes".parse::<IssueMode>().is_err());
    }
}
