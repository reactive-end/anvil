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
    let merged = merge_managed_markdown(existing.as_deref(), template)
        .with_context(|| format!("cannot update the managed block in {}", path.display()))?;
    write_if_changed(path, &merged)
}

pub(crate) fn sync_managed_doc(path: &Path, template: &str, report: &mut SyncReport) -> Result<()> {
    if sync_managed_file(path, template)? {
        report.written_files.push(path.to_path_buf());
    }
    Ok(())
}

/// Replaces the managed block (start marker up to the first end marker after it) and keeps every
/// other byte. A start marker with no end marker after it is an error: guessing where the block
/// ends would delete the user's text on a later sync.
pub(crate) fn merge_managed_markdown(existing: Option<&str>, template: &str) -> Result<String> {
    let Some(current) = existing else {
        return Ok(template.to_owned());
    };
    if current.trim().is_empty() {
        return Ok(template.to_owned());
    }
    if let Some(start) = current.find(MANAGED_START) {
        let Some(rel_end) = current[start..].find(MANAGED_END) else {
            anyhow::bail!(
                "the `{MANAGED_START}` marker has no `{MANAGED_END}` after it; restore the end \
                 marker (or remove the start marker) by hand"
            );
        };
        let end = start + rel_end;
        let before = &current[..start];
        let after = &current[end + MANAGED_END.len()..];
        let replacement = template.trim_end();
        return Ok(format!("{before}{replacement}{after}"));
    }
    let sep = if current.ends_with('\n') { "\n" } else { "\n\n" };
    Ok(format!("{current}{sep}{template}"))
}

#[cfg(test)]
mod tests {
    use super::{MANAGED_END, MANAGED_START, merge_managed_markdown};

    fn block(body: &str) -> String {
        format!("{MANAGED_START}\n{body}\n{MANAGED_END}\n")
    }

    #[test]
    fn replaces_only_the_block_and_is_idempotent() {
        let current = format!("# Mine\n\n{}\nmy notes\n", block("old"));
        let once = merge_managed_markdown(Some(&current), &block("new")).unwrap();
        assert!(once.contains("# Mine") && once.contains("my notes") && once.contains("new"));
        assert!(!once.contains("old"));
        assert_eq!(merge_managed_markdown(Some(&once), &block("new")).unwrap(), once);
    }

    #[test]
    fn a_missing_end_marker_is_an_error_not_a_later_deletion() {
        let current = format!("{MANAGED_START}\nold\nuser text that must survive\n");
        assert!(merge_managed_markdown(Some(&current), &block("new")).is_err());
    }

    #[test]
    fn a_stray_end_before_the_block_does_not_duplicate_it() {
        let current = format!("{MANAGED_END}\nnotes\n{}", block("old"));
        let once = merge_managed_markdown(Some(&current), &block("new")).unwrap();
        assert_eq!(once.matches(MANAGED_START).count(), 1);
        assert_eq!(merge_managed_markdown(Some(&once), &block("new")).unwrap(), once);
    }
}
