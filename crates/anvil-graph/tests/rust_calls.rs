//! Which definition a Rust call means: through `pub use`, a module path, `use super::*`, and inside
//! the arguments of a macro, without mixing up functions that share a name.

use std::fs;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use anvil_graph::model::GraphEdgeKind;
use tempfile::TempDir;

const WORKSPACE: &str = "[workspace]\nmembers = [\"crates/*\"]\n";
const CORE: &str = "[package]\nname = \"shop-core\"\nversion = \"0.1.0\"\n";
const APP: &str = "[package]\nname = \"shop-app\"\nversion = \"0.1.0\"\n";

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, text).expect("write");
}

/// A workspace whose `shop-core` crate re-exports `price::total`, and `extra` files.
fn workspace(extra: &[(&str, &str)]) -> (TempDir, CodeGraphEngine) {
    let dir = TempDir::new().expect("tmp");
    let base = [
        ("Cargo.toml", WORKSPACE),
        ("crates/core/Cargo.toml", CORE),
        ("crates/core/src/lib.rs", "pub mod git;\nmod price;\n\npub use price::total;\n"),
        ("crates/core/src/price.rs", "pub fn total(n: u32) -> u32 {\n    n\n}\n"),
        ("crates/core/src/git.rs", "pub fn changed() -> bool {\n    true\n}\n"),
        ("crates/app/Cargo.toml", APP),
    ];
    for (rel, text) in base.iter().chain(extra) {
        write(dir.path(), rel, text);
    }
    let engine = CodeGraphEngine::build(dir.path(), AnvilConfig::default()).expect("build");
    (dir, engine)
}

/// The files with a call to the function `name` defined in `file`, sorted.
fn callers(engine: &CodeGraphEngine, file: &str, name: &str) -> Vec<String> {
    let graph = &engine.graph;
    let id = format!("sym:{file}::{name}");
    let (target, _) = graph.node_by_id(&id).expect(&id);
    let mut files: Vec<String> = graph
        .edges
        .iter()
        .filter(|e| e.kind == GraphEdgeKind::Calls && e.target == target && !e.is_tombstone())
        .filter_map(|e| graph.get_node(e.source).map(|n| n.file.clone()))
        .collect();
    files.sort();
    files.dedup();
    files
}

#[test]
fn a_function_the_crate_root_re_exports_is_called_through_it() {
    let main = "use shop_core::total;\n\nfn main() {\n    total(1);\n}\n";
    let report = "pub fn show() {\n    println!(\"{}\", shop_core::total(2));\n}\n";
    let (_dir, engine) =
        workspace(&[("crates/app/src/main.rs", main), ("crates/app/src/report.rs", report)]);
    assert_eq!(
        callers(&engine, "crates/core/src/price.rs", "total"),
        ["crates/app/src/main.rs", "crates/app/src/report.rs"]
    );
}

#[test]
fn a_module_path_names_the_file_of_the_function() {
    let main = "mod ui;\n\nuse shop_core::git;\n\nfn main() {\n    git::changed();\n    if crate::ui::badge() {}\n}\n";
    let (_dir, engine) = workspace(&[
        ("crates/app/src/main.rs", main),
        ("crates/app/src/ui.rs", "pub fn badge() -> bool {\n    false\n}\n"),
        ("crates/app/src/other.rs", "pub fn changed() {}\n\npub fn badge() {}\n"),
    ]);
    assert_eq!(callers(&engine, "crates/core/src/git.rs", "changed"), ["crates/app/src/main.rs"]);
    assert_eq!(callers(&engine, "crates/app/src/ui.rs", "badge"), ["crates/app/src/main.rs"]);
    assert!(callers(&engine, "crates/app/src/other.rs", "changed").is_empty());
    assert!(callers(&engine, "crates/app/src/other.rs", "badge").is_empty());
}

#[test]
fn a_child_module_calls_what_its_parent_imports() {
    let hook = "mod stop;\n\nuse shop_core::git::changed;\n\npub fn run() {\n    changed();\n}\n";
    let stop = "use super::*;\n\npub fn gate() -> bool {\n    changed()\n}\n";
    let (_dir, engine) = workspace(&[
        ("crates/app/src/main.rs", "mod hook;\n\nfn main() {\n    hook::run();\n}\n"),
        ("crates/app/src/hook.rs", hook),
        ("crates/app/src/hook/stop.rs", stop),
    ]);
    assert_eq!(
        callers(&engine, "crates/core/src/git.rs", "changed"),
        ["crates/app/src/hook.rs", "crates/app/src/hook/stop.rs"]
    );
}

#[test]
fn a_files_own_function_and_type_come_before_the_ones_it_imports() {
    let own = "use shop_core::git::*;\n\nstruct Local;\n\nimpl Local {\n    fn new() -> Self {\n        Local\n    }\n}\n\nfn changed() {}\n\nfn main() {\n    changed();\n    Local::new();\n    Other::new();\n    assert!(is_ready());\n}\n\nfn is_ready() -> bool {\n    true\n}\n";
    let (_dir, engine) = workspace(&[("crates/app/src/main.rs", own)]);
    assert!(callers(&engine, "crates/core/src/git.rs", "changed").is_empty());
    let main = "crates/app/src/main.rs";
    assert_eq!(callers(&engine, main, "changed"), [main]);
    assert_eq!(callers(&engine, main, "is_ready"), [main], "called inside `assert!`");
    assert_eq!(callers(&engine, main, "Local::new"), [main]);
}

#[test]
fn a_child_module_reaches_a_module_its_parent_imported() {
    let hook = "mod gates;\n\nuse shop_core::{git, price};\n\npub fn run() {}\n";
    let gates = "use super::git::changed;\n\npub fn gate() -> bool {\n    changed()\n}\n";
    let (_dir, engine) = workspace(&[
        ("crates/app/src/main.rs", "mod hook;\n\nfn main() {\n    hook::run();\n}\n"),
        ("crates/app/src/hook.rs", hook),
        ("crates/app/src/hook/gates.rs", gates),
    ]);
    assert_eq!(
        callers(&engine, "crates/core/src/git.rs", "changed"),
        ["crates/app/src/hook/gates.rs"]
    );
}
