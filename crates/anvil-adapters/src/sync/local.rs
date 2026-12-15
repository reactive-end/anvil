//! Files Anvil generates in every clone and keeps out of git: the skills and orchestrator agents
//! `anvil sync` writes for each adapter, and the task ledger. They are listed in a managed block of
//! `.gitignore` (`# anvil:local:start` ... `# anvil:local:end`), files git already tracks are
//! untracked (kept on disk), and a session start writes the skills a fresh clone lacks. The per-user
//! `.claude/settings.local.json` is listed too.
//! `share.skills` / `share.tasks` in `.harness/config.json` keep either one committed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::claude_code::agents::{EXECUTOR_AGENT, ORCHESTRATOR_AGENT};

const BLOCK_START: &str = "# anvil:local:start";
const BLOCK_END: &str = "# anvil:local:end";
const BLOCK_NOTE: &str = "# Written by `anvil sync`: generated in each clone, kept out of git (see `share` in .harness/config.json).";
/// Marker of the files `claude_code::agents` writes (a user's own file keeps being shared).
const AGENT_MARKER: &str = "<!-- anvil:managed:agent -->";

/// Repo-relative paths (`/`-separated, folders ending in `/`) Anvil keeps local in this repository.
pub fn local_paths(repo_root: &Path, target: AdapterTarget, config: &AnvilConfig) -> Vec<String> {
    let mut out = Vec::new();
    if !config.share.skills {
        let mut names: BTreeSet<String> =
            templates::EMBEDDED_SKILLS.iter().map(|s| s.name.to_owned()).collect();
        names.extend(list_subdir_names(&repo_root.join(".harness/skills")).unwrap_or_default());
        for dir in skill_dirs(repo_root, target) {
            let rel = relative(repo_root, &dir);
            out.extend(names.iter().map(|name| format!("{rel}/{name}/")));
            if dir.join("orchestrate/SKILL.md").is_file()
                && is_generated(&dir.join("orchestrate/SKILL.md"))
            {
                out.push(format!("{rel}/orchestrate/"));
            }
        }
        for agent in [ORCHESTRATOR_AGENT, EXECUTOR_AGENT] {
            let path = repo_root.join(".claude/agents").join(format!("{agent}.md"));
            if path.is_file() && is_generated(&path) {
                out.push(format!(".claude/agents/{agent}.md"));
            }
        }
    }
    if !config.share.tasks {
        out.push(".harness/tasks/".to_owned());
        out.push("tasks.json".to_owned());
    }
    // Per person by definition (Anvil writes MCP approvals and the default agent there).
    if target.includes_claude() && repo_root.join(".claude/settings.local.json").is_file() {
        out.push(".claude/settings.local.json".to_owned());
    }
    out
}

/// Rewrites the `.gitignore` block, and stops tracking what it lists, after a command other than
/// `anvil sync` wrote generated files (`anvil orchestrator setup` writes the agents). Returns the
/// notes a sync would print.
pub fn refresh_local_files(repo_root: &Path) -> Result<Vec<String>> {
    let config = AnvilConfig::load_or_default(repo_root)?;
    let mut report = SyncReport::default();
    sync_local_files(repo_root, config.adapters, &mut report)?;
    Ok(report.notes)
}

/// Writes the managed `.gitignore` block and stops tracking what it lists.
pub(super) fn sync_local_files(
    repo_root: &Path,
    target: AdapterTarget,
    report: &mut SyncReport,
) -> Result<()> {
    let config = AnvilConfig::load_or_default(repo_root)?;
    let paths = local_paths(repo_root, target, &config);
    let gitignore = repo_root.join(".gitignore");
    let existing = read_optional_string(&gitignore)?.unwrap_or_default();
    let updated = with_block(&existing, &paths);
    if write_if_changed(&gitignore, &updated)? {
        report.written_files.push(gitignore);
    }
    let untracked = untrack(repo_root, &paths);
    if untracked > 0 {
        report.notes.push(format!(
            "stopped tracking {untracked} Anvil-generated file(s) in git (kept on disk, listed in .gitignore): commit this change once, saying so (`chore: stop tracking {untracked} Anvil-generated files`); each clone's `anvil sync` or session start writes its own."
        ));
    }
    Ok(())
}

/// At session start: writes the skills (and orchestrator agents) a clone lacks, once `anvil sync`
/// keeps them local (its `.gitignore` block is present). Only missing files are written, so a
/// session never rewrites a copy that is already there. Returns the files written.
pub fn restore_local_skills(repo_root: &Path) -> Result<Vec<PathBuf>> {
    let config = AnvilConfig::load_or_default(repo_root)?;
    if config.share.skills || !has_block(repo_root) {
        return Ok(Vec::new());
    }
    let custom_root = repo_root.join(".harness").join("skills");
    let custom_names = list_subdir_names(&custom_root).unwrap_or_default();
    let mut report = SyncReport::default();
    for dir in skill_dirs(repo_root, config.adapters) {
        for skill in templates::EMBEDDED_SKILLS {
            let dst = dir.join(skill.name).join("SKILL.md");
            if !custom_names.contains(skill.name) && !dst.exists() {
                write_if_changed(&dst, skill.skill_md)?;
                report.written_files.push(dst);
            }
        }
        for name in &custom_names {
            if !dir.join(name).exists() {
                copy_dir_non_destructively(&custom_root.join(name), &dir.join(name), &mut report)?;
            }
        }
    }
    if config.adapters.includes_claude()
        && let Some(orchestrator) = &config.orchestrator
    {
        let agents = repo_root.join(".claude/agents");
        let missing = [ORCHESTRATOR_AGENT, EXECUTOR_AGENT]
            .iter()
            .any(|agent| !agents.join(format!("{agent}.md")).exists());
        if missing || !repo_root.join(".claude/skills/orchestrate/SKILL.md").exists() {
            report.written_files.extend(claude_code::agents::sync_agents(repo_root, orchestrator)?);
        }
    }
    Ok(report.written_files)
}

fn has_block(repo_root: &Path) -> bool {
    std::fs::read_to_string(repo_root.join(".gitignore"))
        .is_ok_and(|text| text.lines().any(|line| line.trim() == BLOCK_START))
}

fn is_generated(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.contains(AGENT_MARKER))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// `existing` with the managed block replaced (or appended, or removed when `paths` is empty).
fn with_block(existing: &str, paths: &[String]) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in existing.lines() {
        match line.trim() {
            BLOCK_START => inside = true,
            BLOCK_END if inside => inside = false,
            _ if !inside => kept.push(line),
            _ => {}
        }
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    if !paths.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(BLOCK_START);
        out.push('\n');
        out.push_str(BLOCK_NOTE);
        out.push('\n');
        for path in paths {
            out.push('/');
            out.push_str(path);
            out.push('\n');
        }
        out.push_str(BLOCK_END);
        out.push('\n');
    }
    out
}

/// Removes `paths` from git's index (the files stay on disk); returns how many files it untracked.
fn untrack(repo_root: &Path, paths: &[String]) -> usize {
    if paths.is_empty() || !is_git_work_tree(repo_root) {
        return 0;
    }
    let specs: Vec<&str> = paths.iter().map(|p| p.trim_end_matches('/')).collect();
    let Ok(listed) = Command::new("git")
        .args(["ls-files", "-z", "--"])
        .args(&specs)
        .current_dir(repo_root)
        .output()
    else {
        return 0;
    };
    let tracked = listed.stdout.split(|b| *b == 0).filter(|f| !f.is_empty()).count();
    if tracked == 0 {
        return 0;
    }
    let removed = Command::new("git")
        .args(["rm", "-r", "--cached", "--quiet", "--ignore-unmatch", "--"])
        .args(&specs)
        .current_dir(repo_root)
        .output();
    if removed.is_ok_and(|out| out.status.success()) { tracked } else { 0 }
}

fn is_git_work_tree(repo_root: &Path) -> bool {
    Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(repo_root)
        .output()
        .is_ok_and(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "true"
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_is_replaced_in_place_and_removed_when_empty() {
        let user = "node_modules/\n.harness/.state/\n";
        let first = with_block(user, &["tasks.json".to_owned()]);
        assert!(first.starts_with(user), "{first}");
        assert!(first.contains("# anvil:local:start\n") && first.contains("/tasks.json\n"));
        let second = with_block(&first, &[".claude/skills/visual-qa/".to_owned()]);
        assert!(!second.contains("/tasks.json") && second.contains("/.claude/skills/visual-qa/"));
        assert_eq!(second.matches(BLOCK_START).count(), 1);
        assert_eq!(with_block(&second, &[]), user);
    }
}
