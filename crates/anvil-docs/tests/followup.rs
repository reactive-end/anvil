//! `task_done` docs follow-up: concepts to refresh, modules worth a new concept, or a hint to start
//! the docs, from the files a task touched.

use std::fs;
use std::path::Path;
use std::process::Command;

use anvil_core::config::AnvilConfig;
use anvil_docs::followup::{WORTH_LINES, for_task};
use anvil_graph::CodeGraphEngine;
use chrono::{Duration, Utc};
use tempfile::TempDir;

const SERVICE: &str = "export function placeOrder(id: string): string {\n  return id;\n}\n";
const INVOICE: &str = "export function totalInvoice(n: number): number {\n  return n;\n}\n";

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .current_dir(root)
        .output()
        .expect("git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn concept(generated_at: &str) -> String {
    format!(
        "---\ntype: Code Module\ntitle: orders\ndescription: Order placement\ngenerated:\n  by: anvil/test\n  at: \"{generated_at}\"\nx-anvil-paths:\n  - src/orders/**\n---\n# Purpose\n\nPlaces orders.\n"
    )
}

/// A committed repository with a documented `orders` module and an undocumented `billing` one.
fn repo(generated_at: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "src/orders/service.ts", SERVICE);
    write(root, "src/billing/invoice.ts", INVOICE);
    write(root, ".harness/docs/shop/orders/overview.md", &concept(generated_at));
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "init"]);
    dir
}

fn build_graph(root: &Path) {
    CodeGraphEngine::build(root, AnvilConfig::default()).unwrap().save().unwrap();
}

fn files(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn a_task_lists_stale_concepts_and_new_modules_but_not_tests() {
    let dir = repo("2020-01-01T00:00:00Z");
    let root = dir.path();
    write(root, "src/orders/service.ts", &format!("{SERVICE}export const LIMIT = 3;\n"));
    write(root, "src/billing/tax.ts", "export function tax(n: number): number {\n  return n;\n}\n");
    write(root, "src/billing/tax.test.ts", "test('tax', () => {});\n");
    build_graph(root);

    let started = Utc::now() - Duration::hours(1);
    let touched =
        files(&["src/orders/service.ts", "src/billing/tax.ts", "src/billing/tax.test.ts"]);
    let followup = for_task(root, &AnvilConfig::default(), &touched, Some(started));

    assert_eq!(followup.refresh, ["shop/orders"]);
    assert_eq!(followup.create.len(), 1, "{followup:?}");
    let module = &followup.create[0];
    assert_eq!((module.project.as_str(), module.module.as_str()), ("shop", "billing"));
    assert!(module.paths.iter().any(|p| p == "src/billing/**"), "{:?}", module.paths);
    assert_eq!(module.files, ["src/billing/tax.ts"], "tests are not documented on their own");
    assert!(!followup.no_bundle);

    let lines = followup.instructions();
    assert!(lines[0].contains("anvil docs refresh shop/orders"), "{lines:?}");
    assert!(
        lines[1].contains("anvil docs new billing --project shop --paths 'src/billing/**'"),
        "{lines:?}"
    );
}

#[test]
fn a_concept_refreshed_during_the_task_and_a_small_change_ask_for_nothing() {
    let later = (Utc::now() + Duration::hours(1)).to_rfc3339();
    let dir = repo(&later);
    let root = dir.path();
    write(root, "src/orders/service.ts", &format!("{SERVICE}export const LIMIT = 3;\n"));
    write(root, "src/billing/invoice.ts", &format!("{INVOICE}export const VAT = 19;\n"));
    build_graph(root);

    let touched = files(&["src/orders/service.ts", "src/billing/invoice.ts"]);
    let followup =
        for_task(root, &AnvilConfig::default(), &touched, Some(Utc::now() - Duration::hours(1)));
    assert!(followup.is_empty(), "{followup:?}");
}

#[test]
fn a_repository_without_docs_is_told_to_start_them_only_for_a_real_change() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "src/app.ts", SERVICE);
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "init"]);

    let small = for_task(root, &AnvilConfig::default(), &files(&["src/app.ts"]), None);
    assert!(small.is_empty(), "an unchanged file is no reason: {small:?}");

    let body: String = (0..WORTH_LINES).map(|i| format!("export const V{i} = {i};\n")).collect();
    write(root, "src/feature.ts", &body);
    let big = for_task(root, &AnvilConfig::default(), &files(&["src/feature.ts"]), None);
    assert!(big.no_bundle, "{big:?}");
    assert!(big.instructions()[0].contains("anvil docs init"), "{:?}", big.instructions());

    let mut quiet = AnvilConfig::default();
    quiet.docs.suggest_on_task_done = false;
    assert!(for_task(root, &quiet, &files(&["src/feature.ts"]), None).is_empty());
}
