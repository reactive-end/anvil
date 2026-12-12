//! `hooks` section of `.harness/config.json`: what the agent hooks Anvil installs do when they
//! fail, and how they keep long shell output out of the model's context.

use serde::{Deserialize, Serialize};

/// Lines of shell output kept whole before the hook shortens it.
pub const DEFAULT_COMPRESS_OUTPUT_LINES: usize = 300;

/// Hook behaviour shared by the adapters that support it (Claude Code today).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HooksConfig {
    /// The gating hooks (`PreToolUse`, `PreSkillShellCommand`) block the action when the hook
    /// itself fails: it crashes, times out or cannot start (Claude Code `onFailure: "block"`).
    /// On by default; turn it off where teammates run Claude Code without Anvil installed, since
    /// a missing `anvil` binary then blocks every tool call.
    #[serde(default = "default_true")]
    pub fail_closed: bool,
    /// Shell output longer than this many lines (or 200 characters per line on average) reaches
    /// the model as its head and tail plus the path of the full log; `0` turns it off.
    #[serde(default = "default_compress_output_lines")]
    pub compress_output_lines: usize,
}

impl Default for HooksConfig {
    fn default() -> Self {
        Self { fail_closed: true, compress_output_lines: DEFAULT_COMPRESS_OUTPUT_LINES }
    }
}

impl HooksConfig {
    /// `true` when nothing was changed, so the section is left out of the saved file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Characters of output kept whole before the hook shortens it.
    pub fn compress_output_chars(&self) -> usize {
        self.compress_output_lines.saturating_mul(200)
    }
}

fn default_true() -> bool {
    true
}

fn default_compress_output_lines() -> usize {
    DEFAULT_COMPRESS_OUTPUT_LINES
}
