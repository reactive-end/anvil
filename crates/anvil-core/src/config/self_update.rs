//! How Anvil keeps itself up to date against its GitHub releases (`anvil update`).

use serde::{Deserialize, Serialize};

/// What a new session does about newer Anvil releases.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// Check once a day in the background and install a newer release. Opt-in: a release is only
    /// checked against a checksum published next to it.
    Auto,
    /// Check once a day and tell the session that a newer release exists (default).
    #[default]
    Notify,
    /// Never check; `anvil update` still works on request.
    Off,
}

impl UpdateMode {
    /// The lowercase name used on the command line and in `config.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Notify => "notify",
            Self::Off => "off",
        }
    }
}

impl std::str::FromStr for UpdateMode {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> anyhow::Result<Self> {
        match text {
            "auto" => Ok(Self::Auto),
            "notify" => Ok(Self::Notify),
            "off" => Ok(Self::Off),
            other => anyhow::bail!("unknown update mode `{other}` (auto, notify, off)"),
        }
    }
}

/// Settings of the self update.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateConfig {
    #[serde(default)]
    pub mode: UpdateMode,
}

impl UpdateConfig {
    /// `true` when nothing was changed, so the section is left out of the saved file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_are_only_announced_unless_the_user_asks_for_more() {
        let cfg: UpdateConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.mode, UpdateMode::Notify);
        let cfg: UpdateConfig = serde_json::from_str(r#"{"mode":"auto"}"#).unwrap();
        assert_eq!(cfg.mode, UpdateMode::Auto);
        assert!(!cfg.is_default(), "a chosen `auto` is written to the file");
        assert_eq!("off".parse::<UpdateMode>().unwrap(), UpdateMode::Off);
        assert!("sometimes".parse::<UpdateMode>().is_err());
    }
}
