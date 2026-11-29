//! `sync::outdated_files`: the agent instructions `anvil sync` would rewrite.

use std::fs;
use std::path::{Path, PathBuf};

use anvil_adapters::sync;
use anvil_core::config::AdapterTarget;
use tempfile::TempDir;

fn synced(target: AdapterTarget) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    sync::init_repo_with_adapter(dir.path(), Some(target)).expect("init");
    dir
}

fn outdated(root: &Path) -> Vec<String> {
    sync::outdated_files(root)
        .expect("outdated")
        .iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn a_fresh_sync_has_nothing_outdated() {
    for target in [AdapterTarget::Claude, AdapterTarget::Antigravity, AdapterTarget::All] {
        let dir = synced(target);
        assert!(outdated(dir.path()).is_empty(), "{target:?}: {:?}", outdated(dir.path()));
    }
}

#[test]
fn an_edited_block_and_a_missing_or_changed_skill_are_reported() {
    let dir = synced(AdapterTarget::Claude);
    let root = dir.path();
    let claude_md = root.join("CLAUDE.md");
    let text = fs::read_to_string(&claude_md).expect("CLAUDE.md");
    fs::write(&claude_md, text.replace("Lookup order", "Look-up order")).expect("edit");
    fs::remove_dir_all(root.join(".claude/skills/living-docs")).expect("remove skill");
    fs::write(root.join(".claude/skills/visual-qa/SKILL.md"), "old\n").expect("edit skill");
    assert_eq!(
        outdated(root),
        ["CLAUDE.md", ".claude/skills/visual-qa/SKILL.md", ".claude/skills/living-docs/SKILL.md"]
    );
    sync::sync_repo(root).expect("sync");
    assert!(outdated(root).is_empty(), "{:?}", outdated(root));
}

#[test]
fn text_outside_the_block_crlf_and_custom_skills_are_not_drift() {
    let dir = synced(AdapterTarget::Claude);
    let root = dir.path();
    let claude_md = root.join("CLAUDE.md");
    // The embedded template has the line endings of the checkout; start from LF to write CRLF.
    let text = fs::read_to_string(&claude_md).expect("CLAUDE.md").replace("\r\n", "\n");
    fs::write(&claude_md, format!("# My notes\n\n{text}\nMore notes.\n").replace('\n', "\r\n"))
        .expect("user text");
    let custom = root.join(".harness/skills/visual-qa");
    fs::create_dir_all(&custom).expect("custom skill dir");
    fs::write(custom.join("SKILL.md"), "---\nname: visual-qa\n---\nOurs.\n").expect("custom");
    fs::write(root.join(".claude/skills/visual-qa/SKILL.md"), "---\nname: visual-qa\n---\nOurs.\n")
        .expect("synced custom");
    assert!(outdated(root).is_empty(), "{:?}", outdated(root));
}

#[test]
fn a_block_without_its_end_marker_is_an_error() {
    let dir = synced(AdapterTarget::Claude);
    let claude_md: PathBuf = dir.path().join("CLAUDE.md");
    fs::write(&claude_md, "<!-- anvil:managed:start -->\nno end\n").expect("broken");
    assert!(sync::outdated_files(dir.path()).is_err());
}
