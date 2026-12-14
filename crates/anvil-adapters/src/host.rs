//! Signals that Claude Code is in use on this machine, so adapter auto-detection does not wire a
//! repository for another tool only while Claude Code (CLI or IDE extension) is the one that works in it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anvil_core::user_config::home_dir;

/// Executable names of the Claude Code CLI.
const CLAUDE_BINARIES: &[&str] = &["claude", "claude.exe", "claude.cmd"];
/// Extension folders of VS Code and its forks, where the Claude Code extension installs.
const EXTENSION_DIRS: &[&str] =
    &[".vscode/extensions", ".vscode-insiders/extensions", ".cursor/extensions"];
/// Folder-name prefix of the Claude Code IDE extension.
const EXTENSION_PREFIX: &str = "anthropic.claude-code";

/// What this machine says about Claude Code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostSignals {
    /// `CLAUDECODE=1`: run from a Claude Code hook or tool, or from an IDE terminal with its extension.
    pub inside_claude_code: bool,
    /// `~/.claude`, the `claude` CLI on `PATH`, or the IDE extension.
    pub claude_code_installed: bool,
}

impl HostSignals {
    /// Reads the environment, `PATH`, and the home directory.
    pub fn detect() -> Self {
        Self {
            inside_claude_code: std::env::var("CLAUDECODE").is_ok_and(|v| v.trim() == "1"),
            claude_code_installed: claude_code_installed(
                home_dir().as_deref(),
                std::env::var_os("PATH"),
            ),
        }
    }

    /// Claude Code runs this command or is installed.
    pub fn claude_code(self) -> bool {
        self.inside_claude_code || self.claude_code_installed
    }

    /// Why Claude Code counts as present, for messages.
    pub fn claude_code_reason(self) -> &'static str {
        if self.inside_claude_code {
            "this runs inside Claude Code"
        } else {
            "Claude Code is installed on this machine"
        }
    }
}

/// `~/.claude`, a `claude` executable on `path_var`, or the extension in a VS Code-style editor.
pub fn claude_code_installed(home: Option<&Path>, path_var: Option<OsString>) -> bool {
    if home.is_some_and(|h| h.join(".claude").is_dir() || has_extension(h)) {
        return true;
    }
    path_var.is_some_and(|raw| {
        std::env::split_paths(&raw)
            .any(|dir| CLAUDE_BINARIES.iter().any(|bin| dir.join(bin).is_file()))
    })
}

fn has_extension(home: &Path) -> bool {
    EXTENSION_DIRS.iter().map(|rel| home.join(rel)).any(|dir: PathBuf| {
        std::fs::read_dir(dir).is_ok_and(|entries| {
            entries.flatten().any(|e| e.file_name().to_string_lossy().starts_with(EXTENSION_PREFIX))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_code_is_found_by_its_home_folder_cli_or_ide_extension() {
        let empty = tempfile::tempdir().unwrap();
        assert!(!claude_code_installed(Some(empty.path()), Some(OsString::new())));
        assert!(!claude_code_installed(None, None));

        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        assert!(claude_code_installed(Some(home.path()), None));

        let ide = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(
            ide.path().join(".vscode/extensions/anthropic.claude-code-2.1.300"),
        )
        .unwrap();
        assert!(claude_code_installed(Some(ide.path()), None));

        let bin = tempfile::tempdir().unwrap();
        std::fs::write(bin.path().join("claude.exe"), "").unwrap();
        let path = std::env::join_paths([bin.path()]).unwrap();
        assert!(claude_code_installed(Some(empty.path()), Some(path)));
    }

    #[test]
    fn running_inside_claude_code_wins_the_reason() {
        let inside = HostSignals { inside_claude_code: true, claude_code_installed: true };
        assert!(inside.claude_code());
        assert_eq!(inside.claude_code_reason(), "this runs inside Claude Code");
        let installed = HostSignals { inside_claude_code: false, claude_code_installed: true };
        assert_eq!(installed.claude_code_reason(), "Claude Code is installed on this machine");
        assert!(!HostSignals::default().claude_code());
    }
}
