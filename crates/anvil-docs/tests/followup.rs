//! Docs follow-up of finished work: concepts to refresh or fill, modules worth a new concept, or a
//! hint to start the docs, from the files a task or a turn touched.

use std::fs;
use std::path::Path;
use std::process::Command;

use anvil_core::config::AnvilConfig;
use anvil_docs::changes::Documented;
use anvil_docs::followup::{WORTH_LINES, for_task, for_turn};
use anvil_docs::git::committed_since;
use anvil_graph::CodeGraphEngine;
use chrono::{DateTime, Duration, Utc};
use tempfile::TempDir;

const SERVICE: &str = "export function placeOrder(id: string): string {\n  return id;\n}\n";
const INVOICE: &str = "export function totalInvoice(n: number): number {\n  return n;\n}\n";

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Commits made before the work under test began.
fn earlier() -> DateTime<Utc> {
    Utc::now() - Duration::days(2)
}

fn git(root: &Path, args: &[&str]) {
    git_at(root, earlier(), args);
}

fn git_at(root: &Path, at: DateTime<Utc>, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .env("GIT_COMMITTER_DATE", at.to_rfc3339())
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

fn many_lines() -> String {
    (0..WORTH_LINES).map(|i| format!("export const V{i} = {i};\n")).collect()
}

/// The way most work ends: committed first, closed after. Counting from `HEAD` found nothing.
#[test]
fn work_committed_before_the_task_closes_is_still_counted() {
    let dir = repo("2020-01-01T00:00:00Z");
    let root = dir.path();
    let started = Utc::now() - Duration::hours(1);
    write(root, "src/login/login.ts", &many_lines());
    git(root, &["add", "-A"]);
    git_at(root, Utc::now(), &["commit", "-q", "-m", "feat: login"]);
    build_graph(root);

    let touched = files(&["src/login/login.ts"]);
    let followup = for_task(root, &AnvilConfig::default(), &touched, Some(started));
    assert_eq!(followup.create.len(), 1, "{followup:?}");
    assert_eq!(followup.create[0].key(), "shop/login");
    assert_eq!(followup.create[0].changed_lines, WORTH_LINES);
    assert_eq!(
        for_turn(root, &AnvilConfig::default(), &touched, started, &Documented::new()),
        followup
    );
}

#[test]
fn a_turn_only_lists_large_changes() {
    let dir = repo("2020-01-01T00:00:00Z");
    let root = dir.path();
    let started = Utc::now() - Duration::hours(1);
    write(root, "src/orders/service.ts", &format!("{SERVICE}export const LIMIT = 3;\n"));
    write(root, "src/login/login.ts", SERVICE);
    build_graph(root);

    let touched = files(&["src/orders/service.ts", "src/login/login.ts"]);
    let small = for_turn(root, &AnvilConfig::default(), &touched, started, &Documented::new());
    assert!(small.is_empty(), "{small:?}");

    write(root, "src/orders/service.ts", &format!("{SERVICE}{}", many_lines()));
    let large = for_turn(root, &AnvilConfig::default(), &touched, started, &Documented::new());
    assert_eq!(large.refresh, ["shop/orders"]);
    assert!(large.create.is_empty(), "{large:?}");
}

#[test]
fn a_concept_left_with_its_template_hints_is_not_documentation() {
    let dir = repo("2020-01-01T00:00:00Z");
    let root = dir.path();
    let now = Utc::now().to_rfc3339();
    let hint = anvil_docs::lang::hints(anvil_core::config::docs::DocsLanguage::Es)[2];
    let text = concept(&now).replace("Places orders.", &format!("Places orders.\n\n{hint}"));
    write(root, ".harness/docs/shop/orders/overview.md", &text);
    write(root, "src/orders/service.ts", &format!("{SERVICE}{}", many_lines()));

    let started = Utc::now() - Duration::hours(1);
    let touched = files(&["src/orders/service.ts"]);
    let followup = for_turn(root, &AnvilConfig::default(), &touched, started, &Documented::new());
    assert_eq!(followup.fill, ["shop/orders"], "{followup:?}");
    assert!(followup.refresh.is_empty(), "named once");
    assert!(followup.instructions()[0].contains("anvil docs refresh shop/orders"));
}

#[test]
fn a_repository_without_docs_is_told_which_modules_to_document() {
    let dir = repo("2020-01-01T00:00:00Z");
    let root = dir.path();
    fs::remove_dir_all(root.join(".harness/docs")).unwrap();
    build_graph(root);
    // Written by a shell command, so no hook put it in the graph.
    write(root, "src/login/login.ts", &many_lines());

    let started = Utc::now() - Duration::hours(1);
    let touched = files(&["src/login/login.ts"]);
    let followup = for_turn(root, &AnvilConfig::default(), &touched, started, &Documented::new());
    assert!(followup.no_bundle);
    assert_eq!(followup.create.len(), 1, "{followup:?}");
    assert_eq!(followup.create[0].module, "login");
    let lines = followup.instructions();
    assert!(lines[0].contains("anvil docs init") && lines[1].contains("anvil docs new login"));
}

#[test]
fn only_the_users_own_recent_commits_are_their_work() {
    let dir = repo("2020-01-01T00:00:00Z");
    let root = dir.path();
    git(root, &["config", "user.email", "t@example.com"]);
    let started = Utc::now() - Duration::hours(1);
    let commit = |file: &str, email: &str, at: DateTime<Utc>| {
        write(root, file, SERVICE);
        git(root, &["add", "-A"]);
        let who = format!("user.email={email}");
        git_at(root, at, &["-c", &who, "commit", "-q", "-m", file]);
    };
    commit("src/old.ts", "t@example.com", started - Duration::hours(2));
    commit("src/pulled.ts", "mate@example.com", Utc::now());
    commit("src/mine.ts", "t@example.com", Utc::now());
    assert_eq!(committed_since(root, started), ["src/mine.ts"]);
}

/// `scaffold` plans folders; a large file right in the source root would never be asked for.
#[test]
fn a_large_loose_file_gets_a_document_of_its_own() {
    let dir = repo("2020-01-01T00:00:00Z");
    let root = dir.path();
    build_graph(root);
    let started = Utc::now() - Duration::hours(1);
    for file in ["src/login.ts", "src/small.ts", "vite.config.ts", "src/main.ts"] {
        let text = if file == "src/small.ts" { SERVICE.to_owned() } else { many_lines() };
        write(root, file, &text);
    }
    let touched = files(&["src/login.ts", "src/small.ts", "vite.config.ts", "src/main.ts"]);
    let followup = for_turn(root, &AnvilConfig::default(), &touched, started, &Documented::new());
    let found: Vec<(String, &str)> =
        followup.create.iter().map(|m| (m.key(), m.paths[0].as_str())).collect();
    let expected =
        [("shop/login".to_owned(), "src/login.ts"), ("shop/shop".to_owned(), "src/main.ts")];
    assert_eq!(found, expected);
}
