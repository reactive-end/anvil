//! Auto-detection keeps Claude Code wired when it is in use, even in a repository whose only
//! agent file is `AGENTS.md`, which many tools besides Antigravity read.

use std::fs;

use anvil_adapters::host::HostSignals;
use anvil_adapters::sync::{claude_unwired_warning, infer_adapters_with_reason};
use anvil_core::config::AdapterTarget;
use tempfile::tempdir;

const NO_CLAUDE: HostSignals =
    HostSignals { inside_claude_code: false, claude_code_installed: false };
const CLAUDE_INSTALLED: HostSignals =
    HostSignals { inside_claude_code: false, claude_code_installed: true };
const INSIDE_CLAUDE: HostSignals =
    HostSignals { inside_claude_code: true, claude_code_installed: false };

#[test]
fn agents_md_alone_wires_both_when_claude_code_is_in_use() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("AGENTS.md"), "# Agents\n").unwrap();

    let (target, reason) = infer_adapters_with_reason(dir.path(), NO_CLAUDE);
    assert_eq!(target, AdapterTarget::Antigravity, "{reason}");

    let (target, reason) = infer_adapters_with_reason(dir.path(), CLAUDE_INSTALLED);
    assert_eq!(target, AdapterTarget::All);
    assert!(reason.contains("Claude Code is installed"), "{reason}");

    let (target, reason) = infer_adapters_with_reason(dir.path(), INSIDE_CLAUDE);
    assert_eq!(target, AdapterTarget::All);
    assert!(reason.contains("runs inside Claude Code"), "{reason}");
}

#[test]
fn an_agents_folder_also_keeps_claude_code_wired() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".agents")).unwrap();
    assert_eq!(infer_adapters_with_reason(dir.path(), INSIDE_CLAUDE).0, AdapterTarget::All);
    assert_eq!(infer_adapters_with_reason(dir.path(), NO_CLAUDE).0, AdapterTarget::Antigravity);
}

#[test]
fn claude_files_and_other_tools_keep_their_detection() {
    let claude = tempdir().unwrap();
    fs::write(claude.path().join("CLAUDE.md"), "# Claude\n").unwrap();
    assert_eq!(infer_adapters_with_reason(claude.path(), NO_CLAUDE).0, AdapterTarget::Claude);

    let codex = tempdir().unwrap();
    fs::create_dir_all(codex.path().join(".codex")).unwrap();
    fs::write(codex.path().join("AGENTS.md"), "# Agents\n").unwrap();
    let (target, reason) = infer_adapters_with_reason(codex.path(), INSIDE_CLAUDE);
    assert_eq!(target, AdapterTarget::Codex);
    assert_eq!(reason, "`.codex/` found");

    let empty = tempdir().unwrap();
    assert_eq!(infer_adapters_with_reason(empty.path(), NO_CLAUDE).0, AdapterTarget::All);
}

#[test]
fn the_warning_names_the_adapter_and_the_fix() {
    let text = claude_unwired_warning(AdapterTarget::Antigravity);
    assert!(text.contains("`antigravity` only"), "{text}");
    assert!(text.contains("anvil sync --adapter all"), "{text}");
}
