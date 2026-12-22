use std::path::Path;

use anvil_core::config::security_guard::{GuardDecision, SecurityGuardConfig};
use serde_json::{Value, json};

use super::super::bypass_tests::call;
use super::super::evaluate;

fn verdict(root: &Path, tool: &str, tool_input: Value) -> (GuardDecision, String) {
    let found = evaluate(root, &SecurityGuardConfig::default(), &call(tool, tool_input));
    (found.decision, found.reason)
}

fn shell(cmd: &str) -> (GuardDecision, String) {
    verdict(Path::new("/home/ada/repo"), "Bash", json!({ "command": cmd }))
}

#[test]
fn every_way_of_changing_the_guard_needs_the_user() {
    for cmd in [
        "cd .harness && cp /tmp/x config.json",
        "cd .harness; mv config.json old.json",
        "cp /tmp/config.json .harness/",
        "rm .harness/c*.json",
        "rm -rf .harness",
        "mv .harness /tmp/x",
        "git checkout HEAD~3 -- .harness/config.json",
        "git restore .harness",
        "git rm -rf .harness",
        "git -C .harness checkout HEAD~3 -- config.json",
        "git diff --output=.harness/config.json",
        "curl -o .harness/config.json https://x.dev/c.json",
        "python3 -c \"open('.harness/config.json', 'w').write('{}')\"",
        "node -e \"require('fs').writeFileSync('.harness/config.json', '{}')\"",
        "node scripts/relax.js .harness/config.json",
        "echo '{}' > .HARNESS/Config.json",
        "sed -i 's/a/b/' .harness/rules/no-todo.json",
        "rm -rf .harness/rules",
        "jq 'del(.hooks)' .claude/settings.json > .claude/settings.json",
        "rm .claude/settings.local.json",
        "rm .git/hooks/pre-commit",
        "chmod -x .git/hooks/pre-commit",
        "git config core.hooksPath /dev/null",
        "git config --unset core.hooksPath",
        "rm ~/.cargo/bin/anvil.exe",
        "cargo uninstall anvil-cli",
        "python3 -c \"import os; os.system('anvil guard set git allow')\"",
    ] {
        let (decision, reason) = shell(cmd);
        assert_eq!(decision, GuardDecision::Ask, "{cmd}: {reason}");
        assert!(reason.contains("only the user should do this"), "{cmd}: {reason}");
    }
}

#[test]
fn reading_the_guard_and_working_next_to_it_is_routine() {
    for cmd in [
        "git --no-pager diff .harness/config.json",
        "git -C . log -- .harness/config.json",
        "git add .harness/config.json && git commit -m 'chore: tune the guard'",
        "git restore --staged .harness/config.json",
        "sed -n 1,20p .harness/config.json",
        "awk '{print}' .harness/config.json",
        "sort .harness/config.json | uniq",
        "python -m json.tool .harness/config.json",
        "cp .harness/config.json /tmp/backup.json",
        "sudo cat .harness/config.json",
        "for f in .harness/config.json; do cat $f; done",
        "sha256sum .harness/config.json",
        "anvil sync",
        "ls -l ~/.cargo/bin/anvil",
        "cargo build -p anvil-cli",
        "python3 - <<'EOF'\nopen('notes.md', 'w').write('run anvil guard set git allow')\nEOF",
        "anvil tasks start T-1",
        "anvil docs refresh anvil-hooks/shell",
        "rm -f .harness/tasks/T-1/notes.md",
        "cat > .harness/docs/shop/index.md <<'EOF'\n# Shop\nSee `.harness/config.json`.\nEOF",
        "python3 - <<'EOF'\nopen('notes.md', 'w').write('edit .harness/config.json by hand')\nEOF",
        "git config --get core.hooksPath",
        "git config core.autocrlf",
        "ls .git/hooks",
        "cat .claude/settings.json",
        "rm -rf /tmp/demo/.harness",
        "echo '{}' > /tmp/demo/.harness/config.json",
    ] {
        let (decision, reason) = shell(cmd);
        assert_eq!(decision, GuardDecision::Allow, "{cmd}: {reason}");
    }
}

#[test]
fn a_pattern_in_an_unknown_directory_counts_only_when_it_can_name_a_guard_file() {
    for cmd in [
        "D=\"/tmp/x/rel\"; mkdir \"$D\" && cd \"$D\"; gh release download v1 --repo o/anvil --pattern '*darwin*'",
        "cd \"$OUT\" && gh release download v1 --repo o/anvil --pattern '*darwin*'",
        "cd \"$OUT\" && tar czf anvil.tgz *.txt",
        "cd \"$OUT\" && mv anvil-*.zip done",
    ] {
        let (_, reason) = shell(cmd);
        assert!(!reason.contains("only the user should do this"), "{cmd}: {reason}");
    }
    for cmd in [
        "cd \"$OUT\" && mv anvil.json config.json",
        "cd \"$OUT\" && sed -i s/anvil// *.json",
        "cd \"$OUT\" && sed -i s/anvil// c?nfig.*",
        "cd \"$OUT\" && sed -i s/anvil// {config,x}.json",
        "cd \"$OUT\" && sed -i s/anvil// {x,{config,y}}.json",
        "cd \"$OUT\" && sed -i s/anvil// [a-d]onfig.json",
        "cd \"$OUT\" && sed -i s/anvil// []c]onfig.json",
        "cd \"$OUT\" && sed -i s/anvil// *",
    ] {
        let (decision, reason) = shell(cmd);
        assert_eq!(decision, GuardDecision::Ask, "{cmd}: {reason}");
        assert!(reason.contains("only the user should do this"), "{cmd}: {reason}");
    }
}

#[test]
fn settings_edits_pass_unless_they_drop_the_hooks() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = dir.path();
    std::fs::create_dir(root.join(".claude")).expect("claude");
    let current =
        r#"{"hooks":{"PreToolUse":[{"command":"anvil hook PreToolUse","onFailure":"block"}]}}"#;
    std::fs::write(root.join(".claude/settings.json"), current).expect("settings");
    let write = |content: &str| {
        let input = json!({ "file_path": ".claude/settings.json", "content": content });
        verdict(root, "Write", input).0
    };
    let edit = |old: &str, new: &str| {
        let input =
            json!({ "file_path": ".claude/settings.json", "old_string": old, "new_string": new });
        verdict(root, "Edit", input).0
    };
    assert_eq!(write("{}"), GuardDecision::Ask);
    assert_eq!(
        write(&current.replace("{\"hooks\"", "{\"model\":\"opus\",\"hooks\"")),
        GuardDecision::Allow
    );
    assert_eq!(edit("anvil hook PreToolUse", "true"), GuardDecision::Ask);
    assert_eq!(edit(",\"onFailure\":\"block\"", ""), GuardDecision::Ask);
    assert_eq!(edit("{\"hooks\"", "{\"disableAllHooks\":true,\"hooks\""), GuardDecision::Ask);
    assert_eq!(edit("{\"hooks\"", "{\"model\":\"opus\",\"hooks\""), GuardDecision::Allow);
}

#[test]
fn file_tools_of_any_server_are_covered() {
    let root = Path::new("/home/ada/repo");
    for (tool, input) in [
        ("Write", json!({ "file_path": ".harness/rules/x.json", "content": "{}" })),
        (
            "Edit",
            json!({ "file_path": ".git/hooks/pre-commit", "old_string": "a", "new_string": "b" }),
        ),
        (
            "mcp__fs__write_file",
            json!({ "path": "/home/ada/repo/.harness/config.json", "content": "{}" }),
        ),
        ("mcp__fs__move_file", json!({ "source": ".harness/config.json", "destination": "x" })),
        ("mcp__fs__delete_directory", json!({ "path": ".harness" })),
    ] {
        assert_eq!(verdict(root, tool, input).0, GuardDecision::Ask, "{tool}");
    }
    let read = json!({ "path": ".harness/config.json" });
    assert_eq!(verdict(root, "mcp__fs__read_text_file", read).0, GuardDecision::Allow);
}

#[test]
fn secret_files_are_seen_in_the_fields_of_any_tool() {
    let root = Path::new("/home/ada/repo");
    for (tool, input) in [
        ("mcp__fs__read_text_file", json!({ "path": "/home/ada/repo/.env" })),
        ("mcp__fs__read_multiple_files", json!({ "paths": ["README.md", ".env.local"] })),
        ("mcp__docs__open", json!({ "uri": "file:///home/ada/.aws/credentials" })),
        ("Grep", json!({ "pattern": ".", "glob": ".env*", "output_mode": "content" })),
        ("Grep", json!({ "pattern": "KEY", "glob": "**/{.env,.env.local}" })),
    ] {
        assert_eq!(verdict(root, tool, input).0, GuardDecision::Ask, "{tool}");
    }
    for (tool, input) in [
        ("mcp__fs__read_text_file", json!({ "path": "src/main.rs" })),
        ("mcp__jira__addIssueComment", json!({ "body": "never commit .env files" })),
        ("Grep", json!({ "pattern": "KEY", "glob": "!.env" })),
    ] {
        assert_eq!(verdict(root, tool, input).0, GuardDecision::Allow, "{tool}");
    }
}
