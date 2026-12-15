//! `git commit` from an agent's shell: what the index would remove against what the message says
//! ([`anvil_core::commit_intent`]), judged before the command runs.
//!
//! The index is read as it stands now, plus what `git add -A` or `commit -a` in the same command
//! would stage. That finds deletions left there by something else, which is how they get into an
//! unrelated commit. Commands that rewrite the index on the way, or commit only named paths, pass:
//! the `commit-msg` git hook sees the final index, and where it is installed it is the only judge.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anvil_adapters::contract::{HookOutcome, NormalizedHookInput};
use anvil_core::commit_intent::{Staging, hook_installed, pending_removal, unexplained};
use anvil_core::config::AnvilConfig;
use anvil_core::git::repo_root;
use anvil_core::isolation::resolve;

use crate::payload::{extract_command_field, strip_tool_namespace, working_dir};
use crate::roles::writes::with_directories;
use crate::shell::destructive::split_git_subcommand;
use crate::shell::expand::{Invocation, expand_for_tool};

/// Subcommands after which the index is no longer the one read here.
const REWRITE_INDEX: &[&str] = &[
    "apply",
    "checkout",
    "cherry-pick",
    "merge",
    "mv",
    "pull",
    "read-tree",
    "rebase",
    "reset",
    "restore",
    "revert",
    "rm",
    "stash",
    "switch",
    "update-index",
];

/// Refuses a `git commit` whose message does not account for the files it removes.
pub fn check_commit_intent(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    let (_, cmd) = extract_command_field(input.tool_input.as_ref())?;
    if !config.commit_intent.enabled || !cmd.contains("commit") {
        return None;
    }
    let tool = strip_tool_namespace(input.tool_name.as_deref()).unwrap_or_default();
    let session = working_dir(root, input);
    let commit = find_commit(&session, &expand_for_tool(tool, cmd).invocations)?;
    if hook_installed(&commit.repo) {
        return None;
    }
    let mut message = cmd.to_owned();
    if let Some(text) = commit.message_file.and_then(|file| std::fs::read_to_string(file).ok()) {
        message.push('\n');
        message.push_str(&text);
    }
    let removal = pending_removal(&commit.repo, commit.staging).ok()?;
    unexplained(&removal, &message, &config.commit_intent).map(HookOutcome::deny)
}

/// `true` when the tool call ran `git commit`.
pub fn runs_commit(input: &NormalizedHookInput) -> bool {
    let Some((_, cmd)) = extract_command_field(input.tool_input.as_ref()) else {
        return false;
    };
    let tool = strip_tool_namespace(input.tool_name.as_deref()).unwrap_or_default();
    cmd.contains("commit")
        && expand_for_tool(tool, cmd).invocations.iter().any(|inv| {
            inv.name == "git"
                && split_git_subcommand(&inv.args).is_some_and(|(sub, _)| sub == "commit")
        })
}

/// The first commit of a command line.
struct Commit {
    repo: PathBuf,
    staging: Staging,
    message_file: Option<PathBuf>,
}

fn find_commit(session: &Path, invocations: &[Invocation]) -> Option<Commit> {
    let mut staged: HashMap<PathBuf, Staging> = HashMap::new();
    for (inv, base) in with_directories(invocations) {
        if inv.name != "git" {
            continue;
        }
        let (sub, rest) = split_git_subcommand(&inv.args)?;
        if REWRITE_INDEX.contains(&sub) {
            return None;
        }
        if !matches!(sub, "add" | "commit") {
            continue;
        }
        let dir = run_directory(session, &base?, &inv.args)?;
        let repo = repo_root(&dir).ok()?;
        let staging = staged.entry(repo.clone()).or_default();
        if sub == "add" {
            *staging = (*staging).max(add_staging(rest, dir == repo));
            continue;
        }
        let args = CommitArgs::parse(rest)?;
        return Some(Commit {
            staging: (*staging).max(args.staging),
            message_file: args.file.and_then(|file| resolve(&dir, &file, None)),
            repo,
        });
    }
    None
}

/// Where git runs: the shell's directory, then `-C <dir>`.
fn run_directory(session: &Path, base: &str, args: &[String]) -> Option<PathBuf> {
    let dir = if base.is_empty() { session.to_path_buf() } else { resolve(session, base, None)? };
    let before_subcommand = args.iter().take_while(|arg| !matches!(arg.as_str(), "add" | "commit"));
    let mut words = before_subcommand.peekable();
    while let Some(word) = words.next() {
        if word == "-C" {
            return resolve(&dir, words.peek()?, None);
        }
    }
    Some(dir)
}

fn add_staging(args: &[String], at_top: bool) -> Staging {
    let has = |names: &[&str]| args.iter().any(|arg| names.contains(&arg.as_str()));
    if has(&["-A", "--all", ":/"]) || (at_top && has(&[".", "./"])) {
        Staging::All
    } else if has(&["-u", "--update"]) {
        Staging::Tracked
    } else {
        Staging::Index
    }
}

#[derive(Default)]
struct CommitArgs {
    staging: Staging,
    file: Option<String>,
}

impl CommitArgs {
    /// `None` when the command commits nothing, or only the paths it names.
    fn parse(args: &[String]) -> Option<Self> {
        let mut out = Self::default();
        let mut words = args.iter();
        while let Some(arg) = words.next() {
            match arg.as_str() {
                "--dry-run" | "--" => return None,
                "--all" => out.staging = Staging::Tracked,
                "--file" => out.file = words.next().cloned(),
                "--message" | "--author" | "--date" | "--template" | "--trailer" => {
                    words.next();
                }
                long if long.starts_with("--") => {
                    if let Some(file) = long.strip_prefix("--file=") {
                        out.file = Some(file.to_owned());
                    }
                }
                short if short.starts_with('-') && short.len() > 1 => {
                    let value_at = short.find(['m', 'F', 'C', 'c', 't']).unwrap_or(short.len());
                    if short[..value_at].contains('a') {
                        out.staging = Staging::Tracked;
                    }
                    let Some(flag) = short[value_at..].chars().next() else { continue };
                    let glued = &short[value_at + 1..];
                    let value = if glued.is_empty() {
                        words.next().cloned()
                    } else {
                        Some(glued.to_owned())
                    };
                    if flag == 'F' {
                        out.file = value;
                    }
                }
                _ => return None,
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use anvil_adapters::claude_code;
    use anvil_adapters::contract::{HookEvent, PermissionAction};
    use anvil_core::commit_intent::COMMIT_MSG_HOOK_START;
    use serde_json::json;

    use super::*;

    fn git(root: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(root)
            .output()
            .expect("git");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    /// `shop/` with 30 tracked files that something already dropped from the index.
    fn repo_with_dropped_files() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("dir");
        let root = dir.path().join("shop");
        std::fs::create_dir_all(root.join("skills")).expect("mkdir");
        std::fs::create_dir_all(root.join(".harness")).expect("mkdir");
        git(&root, &["init", "-q"]);
        for i in 0..30 {
            std::fs::write(root.join(format!("skills/s{i}.md")), format!("skill {i}\n"))
                .expect("write");
        }
        std::fs::write(root.join("app.txt"), "app\n").expect("write");
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-qm", "base"]);
        git(&root, &["rm", "-r", "-q", "--cached", "skills"]);
        std::fs::write(root.join("app.txt"), "app 2\n").expect("write");
        (dir, root)
    }

    fn check(root: &Path, command: &str) -> Option<String> {
        let payload = json!({
            "cwd": root.to_string_lossy(),
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        let input = claude_code::parse_input(&payload.to_string(), Some(HookEvent::PreToolUse))
            .expect("payload");
        let outcome = check_commit_intent(root, &AnvilConfig::default(), &input)?;
        assert_eq!(outcome.action, PermissionAction::Deny);
        outcome.reason
    }

    #[test]
    fn a_commit_that_drops_files_silently_is_refused() {
        let (_dir, root) = repo_with_dropped_files();
        for command in [
            "git add app.txt && git commit -m 'test(app): cover it'",
            "git commit -qam 'fix: app'",
            "git -C . commit -m 'fix: app'",
            "cd skills && git commit -m 'fix: app'",
            "bash -c \"git commit -m fix\"",
            "git commit -F - <<'EOF'\nfix: app\nEOF",
        ] {
            let reason = check(&root, command).unwrap_or_else(|| panic!("passed: {command}"));
            assert!(reason.contains("removes 30 files"), "{command}: {reason}");
        }
    }

    #[test]
    fn a_commit_that_says_so_or_undoes_it_passes() {
        let (_dir, root) = repo_with_dropped_files();
        std::fs::write(root.join("msg.txt"), "chore: cleanup\n\nRemoves: 30 files\n").expect("msg");
        for command in [
            "git commit -m 'chore: stop tracking 30 skills'",
            "git commit -F msg.txt",
            "git commit -F - <<'EOF'\nchore: cleanup\n\nRemoves: 30 files\nEOF",
            "git restore --staged -- skills && git commit -am 'fix: app'",
            "git reset -q && git add app.txt && git commit -m 'fix: app'",
            "git add -A && git commit -m 'fix: app'",
            "git commit -m 'fix: app' -- app.txt",
            "git commit --dry-run",
            "git log --grep commit",
            "echo git commit",
        ] {
            assert_eq!(check(&root, command), None, "{command}");
        }
    }

    #[test]
    fn the_commit_msg_hook_is_the_only_judge_where_it_is_installed() {
        let (_dir, root) = repo_with_dropped_files();
        assert!(check(&root, "git commit -m 'fix: app'").is_some());
        let hooks = root.join(".git/hooks");
        std::fs::create_dir_all(&hooks).expect("hooks");
        std::fs::write(hooks.join("commit-msg"), format!("#!/bin/sh\n{COMMIT_MSG_HOOK_START}\n"))
            .expect("hook");
        assert_eq!(check(&root, "git commit -m 'fix: app'"), None);
    }

    #[test]
    fn a_folder_that_is_not_a_repository_passes() {
        let dir = tempfile::tempdir().expect("dir");
        assert_eq!(check(dir.path(), "git commit -m x"), None);
    }
}
