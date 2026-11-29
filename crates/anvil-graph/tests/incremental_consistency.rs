//! An incremental update must give the same blast radius as a full build, whatever order files
//! appear in, and TypeScript resolution must follow ESM `.js` specifiers and array `extends`.

use std::fs;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use tempfile::TempDir;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, content).expect("write");
}

fn impacted(engine: &CodeGraphEngine, file: &str) -> Vec<String> {
    let mut files: Vec<String> = engine
        .blast_radius(&[file.to_owned()], 2)
        .impacted_files
        .into_iter()
        .map(|i| i.file)
        .collect();
    files.sort();
    files
}

fn full(root: &Path) -> CodeGraphEngine {
    let engine = CodeGraphEngine::build(root, AnvilConfig::default()).expect("full build");
    engine.save().expect("save");
    engine
}

#[test]
fn a_file_written_after_its_importer_is_linked_by_incremental_updates() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    write(root, "src/a.ts", "import { b } from './b';\nexport const a = (): number => b;\n");
    let mut engine = full(root);

    write(root, "src/b.ts", "export const b = 1;\n");
    engine.update_incremental().expect("incremental");
    assert_eq!(impacted(&engine, "src/b.ts"), vec!["src/a.ts"]);

    let mut single = full(root);
    fs::remove_file(root.join("src/b.ts")).expect("remove");
    single.update_file("src/b.ts").expect("remove update");
    write(root, "src/b.ts", "export const b = 2;\n");
    single.update_file("src/b.ts").expect("restore update");
    assert_eq!(impacted(&single, "src/b.ts"), vec!["src/a.ts"], "delete then restore");
}

#[test]
fn esm_js_specifiers_resolve_to_typescript_sources() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    write(root, "src/b.ts", "export const b = 1;\n");
    write(root, "src/c.mts", "export const c = 1;\n");
    write(
        root,
        "src/a.ts",
        "import { b } from './b.js';\nimport { c } from './c.mjs';\nexport const a = b + c;\n",
    );
    let engine = full(root);
    assert_eq!(impacted(&engine, "src/b.ts"), vec!["src/a.ts"]);
    assert_eq!(impacted(&engine, "src/c.mts"), vec!["src/a.ts"]);
}

#[test]
fn array_extends_keeps_inherited_paths() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    write(
        root,
        "tsconfig.paths.json",
        r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@lib/*": ["src/lib/*"] } } }"#,
    );
    write(root, "tsconfig.strict.json", r#"{ "compilerOptions": { "strict": true } }"#);
    write(
        root,
        "tsconfig.json",
        r#"{ "extends": ["./tsconfig.paths.json", "./tsconfig.strict.json"] }"#,
    );
    write(root, "src/lib/util.ts", "export const util = 1;\n");
    write(root, "src/app.ts", "import { util } from '@lib/util';\nexport const app = util;\n");
    let engine = full(root);
    assert_eq!(impacted(&engine, "src/lib/util.ts"), vec!["src/app.ts"]);
}

#[test]
fn output_dir_names_are_skipped_only_next_to_a_manifest() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    write(root, "package.json", "{}");
    write(
        root,
        "dist/bundle.ts",
        "import { s } from '../src/storage/store';\nexport const x = s;\n",
    );
    write(root, "src/storage/store.ts", "export const s = 1;\n");
    write(root, "src/app.ts", "import { s } from './storage/store';\nexport const app = s;\n");
    let engine = full(root);
    assert_eq!(impacted(&engine, "src/storage/store.ts"), vec!["src/app.ts"]);
}
