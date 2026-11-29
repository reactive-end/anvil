//! Managed files: the `anvil:managed` block in agent docs, .gitignore entries, and change-only writes.

use super::*;

pub(super) fn sync_gitignore(repo_root: &Path, report: &mut SyncReport) -> Result<()> {
    let path = repo_root.join(".gitignore");
    let existing = if path.exists() {
        fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))?
    } else {
        String::new()
    };

    let has_line = |target: &str| {
        let trimmed = target.trim_end_matches('/');
        existing.lines().map(str::trim).any(|line| line == target || line == trimmed)
    };
    let need_state = !has_line(".harness/.state/");
    let need_worktrees = !has_line(".harness/.worktrees/");
    if !need_state && !need_worktrees {
        return Ok(());
    }

    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    if need_state {
        updated.push_str(".harness/.state/\n");
    }
    if need_worktrees {
        updated.push_str(".harness/.worktrees/\n");
    }
    if write_if_changed(&path, &updated)? {
        report.written_files.push(path);
    }
    Ok(())
}

pub(crate) fn read_optional_string(path: &Path) -> Result<Option<String>> {
    if !path.exists() {
        return Ok(None);
    }
    fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display())).map(Some)
}

pub(crate) fn sync_managed_file(path: &Path, template: &str) -> Result<bool> {
    let existing = read_optional_string(path)?;
    let merged = merge_managed_markdown(existing.as_deref(), template);
    write_if_changed(path, &merged)
}

pub(crate) fn sync_managed_doc(path: &Path, template: &str, report: &mut SyncReport) -> Result<()> {
    if sync_managed_file(path, template)? {
        report.written_files.push(path.to_path_buf());
    }
    Ok(())
}

pub(crate) fn merge_managed_markdown(existing: Option<&str>, template: &str) -> String {
    let Some(current) = existing else {
        return template.to_owned();
    };
    if current.trim().is_empty() {
        return template.to_owned();
    }
    if let (Some(start), Some(end)) = (current.find(MANAGED_START), current.find(MANAGED_END))
        && start < end
    {
        let before = &current[..start];
        let after = &current[end + MANAGED_END.len()..];
        let replacement = template.trim_end();
        return format!("{before}{replacement}{after}");
    }
    let sep = if current.ends_with('\n') { "\n" } else { "\n\n" };
    format!("{current}{sep}{template}")
}
