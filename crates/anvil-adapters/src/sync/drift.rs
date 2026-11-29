//! What `anvil sync` would rewrite: managed blocks of the agent docs and built-in skills that are
//! missing or differ from what this build ships. Read-only, for `anvil doctor` and session start.

use super::*;

/// Paths shown in full by [`summarize_paths`]; the rest are counted.
const SHOWN_PATHS: usize = 3;

/// Repo-relative paths of the synced agent instructions that are missing or out of date.
pub fn outdated_files(repo_root: &Path) -> Result<Vec<PathBuf>> {
    let config = AnvilConfig::load_or_default(repo_root)?;
    let mut outdated = Vec::new();
    for (path, template) in managed_docs(repo_root, config.adapters) {
        let existing = read_optional_string(&path)?;
        let wanted = architecture::with_architecture(template, &config);
        let merged = merge_managed_markdown(existing.as_deref(), &wanted)
            .with_context(|| format!("cannot read the managed block in {}", path.display()))?;
        if !same_text(existing.as_deref(), &merged) {
            outdated.push(path);
        }
    }
    let custom = list_subdir_names(&repo_root.join(".harness").join("skills"))?;
    for dir in skill_dirs(repo_root, config.adapters) {
        for skill in templates::EMBEDDED_SKILLS.iter().filter(|s| !custom.contains(s.name)) {
            let path = dir.join(skill.name).join("SKILL.md");
            if !same_text(read_optional_string(&path)?.as_deref(), skill.skill_md) {
                outdated.push(path);
            }
        }
    }
    Ok(outdated
        .iter()
        .map(|path| path.strip_prefix(repo_root).unwrap_or(path).to_path_buf())
        .collect())
}

/// `CLAUDE.md, .claude/skills/x/SKILL.md (+2 more)`, with `/` separators on every platform.
pub fn summarize_paths(paths: &[PathBuf]) -> String {
    let shown: Vec<String> =
        paths.iter().take(SHOWN_PATHS).map(|p| p.to_string_lossy().replace('\\', "/")).collect();
    match paths.len().saturating_sub(SHOWN_PATHS) {
        0 => shown.join(", "),
        more => format!("{} (+{more} more)", shown.join(", ")),
    }
}

/// Equal text, whatever line endings a checkout gave the file.
fn same_text(existing: Option<&str>, wanted: &str) -> bool {
    existing.is_some_and(|text| text.replace("\r\n", "\n") == wanted.replace("\r\n", "\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_counts_what_it_does_not_show() {
        let paths: Vec<PathBuf> = ["a", "b\\c", "d", "e", "f"].iter().map(PathBuf::from).collect();
        assert_eq!(summarize_paths(&paths), "a, b/c, d (+2 more)");
        assert_eq!(summarize_paths(&paths[..2]), "a, b/c");
    }

    #[test]
    fn line_endings_do_not_count_as_drift() {
        assert!(same_text(Some("a\r\nb\r\n"), "a\nb\n"));
        assert!(!same_text(Some("a\nb\n"), "a\nc\n"));
        assert!(!same_text(None, "a\n"));
    }
}
