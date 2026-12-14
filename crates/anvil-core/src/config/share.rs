//! `share` section of `.harness/config.json`: which files Anvil generates in each clone are also
//! committed for the team. By default neither is: skills and tasks stay local to each clone.

use serde::{Deserialize, Serialize};

/// What Anvil-generated files go into git.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareConfig {
    /// Commit the skills and orchestrator agents `anvil sync` writes (`.claude/skills/visual-qa/`,
    /// ...). Off: they are gitignored, every clone's `anvil sync` or session start writes them.
    #[serde(default)]
    pub skills: bool,
    /// Commit the task ledger (`.harness/tasks/`, `tasks.json`). Off: tasks are local to the clone.
    #[serde(default)]
    pub tasks: bool,
}

impl ShareConfig {
    /// `true` when nothing was changed, so the section is left out of the saved file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
