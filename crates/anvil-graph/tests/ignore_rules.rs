//! The full walk and per-file updates skip the same files: ignore files (inside a git repository or
//! not), hidden paths, and generated or third-party folders.

use std::fs;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use anvil_graph::builder::{collect_source_files, is_indexable};
use tempfile::TempDir;

const SOURCE: &str = "export function answer(): number {\n  return 42;\n}\n";

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A folder that is not a git repository, with root and nested ignore files.
fn project() -> TempDir {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "package.json", "{}\n");
    write(root, ".gitignore", "generated/\n*.gen.ts\n.env\n");
    write(root, "src/app.ts", SOURCE);
    write(root, "src/api.gen.ts", SOURCE);
    write(root, "generated/client.ts", SOURCE);
    write(root, "dist/bundle.js", SOURCE);
    write(root, "node_modules/lib/index.js", SOURCE);
    write(root, ".cache/tool.ts", SOURCE);
    write(root, ".env", "SECRET=1\n");
    write(root, "vendor-src/.gitignore", "*.ts\n!keep.ts\n");
    write(root, "vendor-src/drop.ts", SOURCE);
    write(root, "vendor-src/keep.ts", SOURCE);
    write(root, "tools/.ignore", "scratch.ts\n");
    write(root, "tools/scratch.ts", SOURCE);
    write(root, "tools/build.ts", SOURCE);
    dir
}

#[test]
fn the_walk_applies_ignore_files_outside_a_git_repository() {
    let dir = project();
    let mut files: Vec<String> =
        collect_source_files(dir.path()).into_iter().map(|(_, rel)| rel).collect();
    files.sort();
    assert_eq!(files, ["src/app.ts", "tools/build.ts", "vendor-src/keep.ts"]);
}

#[test]
fn a_single_file_is_judged_like_the_walk() {
    let dir = project();
    let root = dir.path();
    for indexed in ["src/app.ts", "tools/build.ts", "vendor-src/keep.ts", "src/new.ts"] {
        assert!(is_indexable(root, indexed), "{indexed}");
    }
    for skipped in [
        "src/api.gen.ts",
        "generated/client.ts",
        "dist/bundle.js",
        "node_modules/lib/index.js",
        ".cache/tool.ts",
        ".env",
        "vendor-src/drop.ts",
        "tools/scratch.ts",
        "src/notes.txt",
        "../outside.ts",
    ] {
        assert!(!is_indexable(root, skipped), "{skipped}");
    }
}

#[test]
fn editing_an_ignored_file_never_adds_it_to_the_graph() {
    let dir = project();
    let mut engine = CodeGraphEngine::build(dir.path(), AnvilConfig::default()).unwrap();
    write(dir.path(), "generated/client.ts", "export function regenerated(): void {}\n");
    assert!(!engine.update_file("generated/client.ts").unwrap());
    assert!(engine.query("regenerated", 5).is_empty());

    write(dir.path(), "src/app.ts", "export function renamed(): number {\n  return 1;\n}\n");
    assert!(engine.update_file("src/app.ts").unwrap());
    assert!(!engine.query("renamed", 5).is_empty());
}
