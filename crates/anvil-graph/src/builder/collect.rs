//! `.gitignore`-aware repository source file walker using `ignore`.

use std::path::{Path, PathBuf};

use anvil_core::traits::Language;
use ignore::WalkBuilder;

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

/// Collects all supported source files under `repo_root` respecting `.gitignore`.
pub fn collect_source_files(repo_root: &Path) -> Vec<(PathBuf, String)> {
    let mut walker = WalkBuilder::new(repo_root);
    walker.hidden(true).git_ignore(true).git_global(false).git_exclude(true);
    walker.filter_entry(|entry| {
        if entry.depth() == 0 {
            return true;
        }
        if entry.file_type().is_some_and(|ft| ft.is_dir()) {
            let name = entry.file_name().to_str().unwrap_or("");
            if ALWAYS_SKIPPED.contains(&name) {
                return false;
            }
            if OUTPUT_DIRS.contains(&name) && entry.path().parent().is_some_and(is_project_root) {
                return false;
            }
            let norm = entry.path().to_string_lossy().replace('\\', "/");
            if norm.ends_with("/bootstrap/cache") || norm == "bootstrap/cache" {
                return false;
            }
            return true;
        }
        true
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
