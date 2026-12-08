//! How the agent shapes its replies to the person (`anvil brief`), in `~/.anvil/config.json`.

use serde::{Deserialize, Serialize};

/// Reply settings shared by every project of this user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepliesConfig {
    /// Brief replies: the answer first, no preamble, recap or closing offer. Off by default.
    #[serde(default)]
    pub brief: bool,
}

impl RepliesConfig {
    /// `true` when nothing was changed, so the section is left out of the saved file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
