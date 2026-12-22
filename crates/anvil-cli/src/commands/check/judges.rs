//! Changed files that decide what `anvil check` accepts. A change that edits its own judge needs a
//! person to look at that part: a green check proves nothing about it.

use crate::ui;

const FILES: &[&str] = &[
    ".harness/config.json",
    ".harness/evals/baseline.json",
    ".claude/settings.json",
    "CODEOWNERS",
    "clippy.toml",
    "rustfmt.toml",
    "tsconfig.json",
    "phpstan.neon",
    "sonar-project.properties",
];
const FOLDERS: &[&str] = &[".harness/rules/", ".github/", ".husky/"];
const NAME_STARTS: &[&str] = &["eslint.config.", ".eslintrc", "biome.json"];

/// The changed files that set the rules this change is judged by.
pub(super) fn edited(changed: &[String]) -> Vec<&str> {
    changed.iter().map(String::as_str).filter(|path| decides(path)).collect()
}

fn decides(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    FOLDERS.iter().any(|folder| path.starts_with(folder))
        || FILES.iter().any(|file| path == *file || (!file.contains('/') && name == *file))
        || NAME_STARTS.iter().any(|start| name.starts_with(start))
}

pub(super) fn report(changed: &[String]) {
    let edited = edited(changed);
    if !edited.is_empty() {
        println!(
            "  {} this change edits what judges it, so a person must review that part: {}",
            ui::warn_badge(),
            edited.join(", ")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_that_set_the_rules_count() {
        let changed: Vec<String> = [
            ".harness/config.json",
            ".harness/rules/no-foo.json",
            ".github/workflows/ci.yml",
            "web/tsconfig.json",
            "web/eslint.config.mjs",
            "src/config.json",
            ".harness/docs/anvil/index.md",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(edited(&changed), changed[..5].iter().map(String::as_str).collect::<Vec<_>>());
    }
}
