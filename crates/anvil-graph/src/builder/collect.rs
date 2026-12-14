//! `.gitignore`-aware repository source file walker using `ignore`, and the same rules for a single
//! file, so a file the full walk skips never enters the graph through a per-file update.

use std::path::{Path, PathBuf};

use anvil_core::traits::Language;
use ignore::gitignore::GitignoreBuilder;
use ignore::{Match, WalkBuilder};

use crate::model::CodeGraph;

/// Directories that never hold project sources, at any depth.
const ALWAYS_SKIPPED: &[&str] = &[
    ".git",
    ".godot",
    ".harness",
    "node_modules",
    "graphify-out",
    ".dart_tool",
    ".gradle",
    "__pycache__",
    ".venv",
    "venv",
    "out-tsc",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".astro",
];
/// Names that tools use for generated output or third-party code next to a project manifest,
/// but that are ordinary packages elsewhere (`src/storage`, a Kotlin `...build` package).
const OUTPUT_DIRS: &[&str] = &["target", "dist", "build", "coverage", "vendor", "storage"];
const PROJECT_MANIFESTS: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "composer.json",
    "pubspec.yaml",
    "pyproject.toml",
    "setup.py",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "pom.xml",
    "project.godot",
];

fn is_project_root(dir: &Path) -> bool {
    PROJECT_MANIFESTS.iter().any(|manifest| dir.join(manifest).is_file())
}

/// Whether a directory never holds indexed sources: an always-skipped name, build output next to a
/// project manifest, or Laravel's `bootstrap/cache`.
fn is_skipped_dir(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if ALWAYS_SKIPPED.contains(&name) {
        return true;
    }
    if OUTPUT_DIRS.contains(&name) && path.parent().is_some_and(is_project_root) {
        return true;
    }
    let norm = path.to_string_lossy().replace('\\', "/");
    norm.ends_with("/bootstrap/cache") || norm == "bootstrap/cache"
}

/// Collects all supported source files under `repo_root`, skipping hidden paths and what
/// `.gitignore`, `.ignore`, and `.git/info/exclude` exclude (inside a git repository or not).
pub fn collect_source_files(repo_root: &Path) -> Vec<(PathBuf, String)> {
    let mut walker = WalkBuilder::new(repo_root);
    walker.hidden(true).git_ignore(true).git_global(false).git_exclude(true).require_git(false);
    walker.filter_entry(|entry| {
        entry.depth() == 0
            || !entry.file_type().is_some_and(|ft| ft.is_dir())
            || !is_skipped_dir(entry.path())
    });

    let mut out = Vec::new();
    for entry in walker.build().flatten() {
        if !entry.file_type().is_some_and(|ft| ft.is_file()) {
            continue;
        }
        let path = entry.path();
        if is_supported_source(path)
            && let Ok(rel) = path.strip_prefix(repo_root)
        {
            out.push((path.to_path_buf(), CodeGraph::normalize_rel_path(&rel.to_string_lossy())));
        }
    }
    out
}

/// Whether the full walk would index the repo-relative file `rel` (it need not exist): a supported
/// source, outside hidden and skipped directories, and not excluded by an ignore file.
pub fn is_indexable(repo_root: &Path, rel: &str) -> bool {
    let rel = rel.replace('\\', "/");
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if parts.is_empty() || parts.iter().any(|p| p.starts_with('.') || *p == "..") {
        return false;
    }
    let abs = repo_root.join(&rel);
    if !is_supported_source(&abs) {
        return false;
    }
    let mut dir = repo_root.to_path_buf();
    for part in &parts[..parts.len() - 1] {
        dir.push(part);
        if is_skipped_dir(&dir) {
            return false;
        }
    }
    !is_ignored(repo_root, &parts, &abs)
}

/// Applies the ignore files from the repository root down to the file's folder: a deeper file
/// overrides a shallower one and `.ignore` overrides `.gitignore` in the same folder, as in the walk.
fn is_ignored(repo_root: &Path, parts: &[&str], abs: &Path) -> bool {
    let mut ignored = matches!(
        matched(repo_root, &repo_root.join(".git/info/exclude"), abs),
        Some(Match::Ignore(_))
    );
    let mut dir = repo_root.to_path_buf();
    for depth in 0..parts.len() {
        for name in [".gitignore", ".ignore"] {
            match matched(&dir, &dir.join(name), abs) {
                Some(Match::Ignore(_)) => ignored = true,
                Some(Match::Whitelist(_)) => ignored = false,
                _ => {}
            }
        }
        if depth + 1 < parts.len() {
            dir.push(parts[depth]);
        }
    }
    ignored
}

fn matched(dir: &Path, file: &Path, abs: &Path) -> Option<Match<()>> {
    if !file.is_file() {
        return None;
    }
    let mut builder = GitignoreBuilder::new(dir);
    if builder.add(file).is_some() {
        return None;
    }
    let rules = builder.build().ok()?;
    Some(rules.matched_path_or_any_parents(abs, false).map(|_| ()))
}

pub(crate) fn is_supported_source(path: &Path) -> bool {
    if matches!(
        anvil_ast::detect_language(path),
        Language::TypeScript
            | Language::Tsx
            | Language::JavaScript
            | Language::Jsx
            | Language::Html
            | Language::Css
            | Language::Scss
            | Language::Python
            | Language::Kotlin
            | Language::Dart
            | Language::Rust
            | Language::Php
            | Language::Blade
            | Language::GdScript
            | Language::GodotScene
            | Language::GdShader
            | Language::Terraform
            | Language::Shell
    ) {
        return true;
    }
    path.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
        ext.eq_ignore_ascii_case("vue")
            || ext.eq_ignore_ascii_case("svelte")
            || ext.eq_ignore_ascii_case("astro")
    })
}
