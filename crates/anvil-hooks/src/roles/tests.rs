use anvil_adapters::contract::{AdapterKind, HookEvent, PermissionAction};
use serde_json::json;

use super::*;

fn agy_input(tool: &str, args: Value) -> NormalizedHookInput {
    NormalizedHookInput {
        adapter: AdapterKind::Antigravity,
        event: HookEvent::PreToolUse,
        cwd: None,
        session_id: None,
        agent_id: None,
        agent_type: None,
        transcript_path: None,
        tool_use_id: None,
        tool_name: Some(tool.to_owned()),
        tool_input: Some(args),
        tool_output: None,
        prompt: None,
        user_prompt: None,
        details: Default::default(),
    }
}

fn denies(outcome: Option<HookOutcome>) -> bool {
    outcome.is_some_and(|o| o.action == PermissionAction::Deny)
}

#[test]
fn the_agy_scope_is_split_on_newlines_and_cleaned() {
    assert_eq!(
        parse_agy_scope("src/a.rs\n  docs \n\n\r\ntests/b.rs\r\n"),
        Some(vec!["src/a.rs".to_owned(), "docs".to_owned(), "tests/b.rs".to_owned()])
    );
    assert_eq!(parse_agy_scope(""), None);
    assert_eq!(parse_agy_scope(" \n \n"), None);
}

#[test]
fn an_agy_executor_may_write_only_inside_its_scope() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = dir.path();
    let scope = vec!["src".to_owned()];
    let inside = agy_input(
        "write_to_file",
        json!({ "TargetFile": root.join("src").join("a.rs").to_string_lossy() }),
    );
    let outside = agy_input(
        "write_to_file",
        json!({ "TargetFile": root.join("README.md").to_string_lossy() }),
    );
    assert!(check_agy_executor(root, &inside, &scope).is_none());
    assert!(denies(check_agy_executor(root, &outside, &scope)));
    assert!(denies(check_agy_executor(root, &inside, &[])), "an empty scope allows nothing");
}

#[test]
fn an_agy_executor_may_not_commit_or_write_outside_its_scope_from_the_shell() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = dir.path();
    let scope = vec!["src".to_owned()];
    let commit = agy_input("run_command", json!({ "CommandLine": "git commit -m x" }));
    let stray = agy_input("run_command", json!({ "CommandLine": "echo hi > notes.txt" }));
    let read = agy_input("run_command", json!({ "CommandLine": "git status" }));
    assert!(denies(check_agy_executor(root, &commit, &scope)));
    assert!(denies(check_agy_executor(root, &stray, &scope)));
    assert!(check_agy_executor(root, &read, &scope).is_none());
}

#[test]
fn an_executor_may_write_in_the_linked_worktree_its_brief_names() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = dir.path().join("repo");
    let tree = dir.path().join("wt").join("feat");
    let meta = root.join(".git").join("worktrees").join("feat");
    std::fs::create_dir_all(&meta).expect("meta");
    std::fs::create_dir_all(tree.join("src")).expect("tree");
    std::fs::write(meta.join("gitdir"), tree.join(".git").to_string_lossy().as_bytes())
        .expect("gitdir");
    let scope = scope_of(&root, "Fix the parser.\nSCOPE: ../wt/feat/src").expect("scope");
    let inside = agy_input(
        "write_to_file",
        json!({ "TargetFile": tree.join("src").join("a.py").to_string_lossy() }),
    );
    assert!(check_agy_executor(&root, &inside, &scope).is_none());
    assert!(!scope_allows(&scope, &path_key(&tree.join("README.md"))));
    assert!(scope_of(&root, "SCOPE: ../elsewhere/a.py").is_err());
}
