//! `anvil check`: diff-classified Tier 0 / Tier 1 / Tier 2 verification.

mod api_tier;
pub mod commit_msg;
mod docs;
mod failures;
mod judges;
mod tier1;
mod tier2;
mod verdict;

use std::fs;
use std::path::Path;

use crate::commands::ExitCodeError;
use crate::ui;
use anvil_ast::rules::retain_new_code_findings;
use anvil_ast::{analyze_files_parallel, detect_language};
use anvil_core::config::AnvilConfig;
use anvil_core::diff_classifier::{ChangedFile, DiffClassification, classify_files};
use anvil_core::duplication::check_added_duplication;
use anvil_core::fs_util::read_source;
use anvil_core::git::{self, ChangeSet, LineChanges};
use anvil_core::orchestrator_mode::scope_allows;
use anvil_core::ratchet::{evaluate_compiled, load_enforceable_rules};
use anvil_core::sonar::check_cognitive_complexity;
use anvil_core::stats::record_check_outcome;
use anvil_core::test_files::is_test_file;
use anvil_core::test_tampering::{check_inline_test_tampering, check_test_files_tampering};
use anvil_core::traits::{Diagnostic, Language, Severity, Tier};
use anvil_graph::builder::collect_source_files;
use anvil_graph::model::CodeGraph;
use anyhow::Result;
use tier1::{Tier1Options, Tier1Outcome, run_tier1};

/// Options for `anvil check`.
#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    pub full: bool,
    pub tier_override: Option<u8>,
    pub no_tests: bool,
    pub no_cache: bool,
    pub staged: bool,
    /// Check everything since the branch left this ref, committed or not (what CI needs).
    pub base: Option<String>,
    pub sonar: bool,
    pub no_sonar: bool,
    /// Accept a change that a tool the project uses could not verify on this machine.
    pub allow_unverified: bool,
    /// Run the tests that fail on the code before the change too.
    pub against_base: bool,
}

/// Executes `anvil check [--full] [--tier 0|1|2] [--no-tests] [--no-cache] [--staged | --base <ref>] [--sonar] [--no-sonar] [--allow-unverified] [--against-base]`.
///
/// A non-empty `scope` limits the check to changes inside those files or directories.
pub fn execute(root: &Path, opts: &CheckOptions, scope: &[String]) -> Result<()> {
    ui::print_banner_if_tty("Tiered Verification Pipeline");
    let config = AnvilConfig::load_or_default(root)?;
    let run_sonar = wants_sonar(&config, opts);
    let keep = |path: &str| scope.is_empty() || scope_allows(scope, path);
    let change = change_set(root, opts).map_err(git_unavailable)?;
    let (changed_paths, added_paths, classification) =
        classify_change(root, &change, &keep).map_err(git_unavailable)?;
    let mut changes = change.line_changes(root).map_err(git_unavailable)?;
    changes.added.retain(|path, _| keep(path));
    changes.removed_at.retain(|path, _| keep(path));
    let base_tier = resolve_tier(opts.full, opts.tier_override, classification.minimum_tier);
    let raise = api_tier::raises_to_tier2(&config, opts.tier_override, base_tier, &changed_paths);
    let effective_tier = if raise.is_some() { Tier::Tier2 } else { base_tier };

    print_subject(opts, &classification, effective_tier, &changed_paths);
    if let Some(why) = raise {
        println!("  tier raised to Tier2: {why} (--tier 0|1 opts out)");
    }

    let scan = Tier0Scan {
        root,
        config: &config,
        changed: &changed_paths,
        full: opts.full,
        change: &change,
        run_sonar,
        lines: &changes,
    };
    let tier0_errors = run_timed_tier0(&scan)?;
    let mut tier1 = Tier1Outcome { verified: true, ..Tier1Outcome::default() };

    if effective_tier >= Tier::Tier1 && (opts.full || !changed_paths.is_empty()) {
        ui::print_section("Tier 1 · Impact, Typecheck & Tests");
        tier1 = run_tier1(
            root,
            &config,
            &changed_paths,
            &added_paths,
            &changes.added,
            &classification,
            Tier1Options {
                full: opts.full,
                no_tests: opts.no_tests,
                no_cache: opts.no_cache,
                tier0_passed: tier0_errors == 0,
                base: opts.against_base.then_some(change.starts_from()),
            },
        )?;
    }
    let mut tier2_failed = false;
    if effective_tier >= Tier::Tier2 || (opts.sonar && !opts.no_sonar) {
        ui::print_section("Tier 2 · Dependencies & Visual QA");
        // Raising the tier for the API must not start Sonar, which only ran at Tier 2 or on request.
        let sonar_now = run_sonar && (base_tier >= Tier::Tier2 || (opts.sonar && !opts.no_sonar));
        tier2_failed =
            tier2::run_tier2(root, &config, &changed_paths, &classification, opts.full, sonar_now);
    }

    if opts.allow_unverified {
        tier1.missing.clear();
    }
    let verdict = verdict::judge(tier0_errors, &tier1, tier2_failed);
    let _ =
        record_check_outcome(root, verdict.is_ok(), &format!("{effective_tier:?}"), &changed_paths);
    verdict
}

/// Says what is about to be checked, and what it leaves out.
fn print_subject(
    opts: &CheckOptions,
    classification: &DiffClassification,
    tier: Tier,
    changed: &[String],
) {
    println!(
        "{} category={} tier={} changed={} skip_logic_tests={}",
        ui::accent("anvil check:"),
        ui::cyan(&format!("{:?}", classification.primary_category)),
        ui::bold(&format!("{tier:?}")),
        ui::cyan(&changed.len().to_string()),
        classification.skip_logic_tests
    );
    if opts.base.is_some() {
        judges::report(changed);
    } else if changed.is_empty() && !opts.full {
        println!(
            "  nothing to check: no {} changes. `anvil check --base <ref>` checks a branch.",
            if opts.staged { "staged" } else { "uncommitted" }
        );
    }
}

fn change_set(root: &Path, opts: &CheckOptions) -> Result<ChangeSet> {
    match &opts.base {
        Some(reference) => ChangeSet::since(root, reference),
        None if opts.staged => Ok(ChangeSet::Staged),
        None => Ok(ChangeSet::Uncommitted),
    }
}

fn wants_sonar(config: &AnvilConfig, opts: &CheckOptions) -> bool {
    let enabled = config.sonar.enabled || config.subrepos.iter().any(|s| s.sonar_enabled);
    (enabled || opts.sonar) && !opts.no_sonar
}

/// What Tier 0 looks at.
struct Tier0Scan<'a> {
    root: &'a Path,
    config: &'a AnvilConfig,
    changed: &'a [String],
    full: bool,
    change: &'a ChangeSet,
    run_sonar: bool,
    lines: &'a LineChanges,
}

fn run_timed_tier0(scan: &Tier0Scan<'_>) -> Result<usize> {
    let config = scan.config;
    let started = std::time::Instant::now();
    let errors = run_tier0(scan)?;
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    if elapsed_ms > config.tier_budgets.tier0_ms {
        println!(
            "  {} Tier 0 took {elapsed_ms}ms (budget {}ms)",
            ui::warn_badge(),
            config.tier_budgets.tier0_ms
        );
    }
    Ok(errors)
}

/// `check` judges the change git reports; when git cannot report it nothing was verified, and that
/// must fail rather than read as a clean change.
fn git_unavailable(err: anyhow::Error) -> anyhow::Error {
    ExitCodeError::with_message(
        1,
        format!(
            "anvil check cannot list the changes, so nothing was verified: {err:#}. \
             Run it inside a git working tree where `git status` works."
        ),
    )
    .into()
}

type ClassifiedDiff = (Vec<String>, Vec<String>, DiffClassification);

fn classify_change(
    root: &Path,
    change: &ChangeSet,
    keep: &dyn Fn(&str) -> bool,
) -> Result<ClassifiedDiff> {
    let mut paths = change.paths(root)?;
    paths.all.retain(|path| keep(path));
    paths.added.retain(|path| keep(path));
    let diffs = change.tracked_diffs(root)?;
    let changed: Vec<ChangedFile> = paths
        .all
        .iter()
        .map(|p| match diffs.get(p) {
            Some(hunks) if !hunks.is_empty() => ChangedFile::with_hunks(p, hunks.clone()),
            _ => ChangedFile::from_path(p),
        })
        .collect();
    let added = paths.added.iter().map(|p| CodeGraph::normalize_rel_path(p)).collect();
    Ok((paths.all, added, classify_files(&changed)))
}

fn resolve_tier(full: bool, tier_override: Option<u8>, minimum: Tier) -> Tier {
    match tier_override {
        Some(0) => Tier::Tier0,
        Some(1) => Tier::Tier1,
        Some(2) => Tier::Tier2,
        _ if full => Tier::Tier2,
        _ => minimum,
    }
}

fn run_tier0(scan: &Tier0Scan<'_>) -> Result<usize> {
    let Tier0Scan { root, config, changed, full, lines: changes, .. } = *scan;
    let staged = *scan.change == ChangeSet::Staged;
    let added_lines = &changes.added;
    let targets: Vec<String> = if full {
        collect_source_files(root).into_iter().map(|(_, rel)| rel).collect()
    } else if !changed.is_empty() {
        changed.to_vec()
    } else {
        Vec::new()
    };

    let mut loaded: Vec<(String, String)> = Vec::new();
    for rel in &targets {
        // `--staged` (the pre-commit hook) judges what the commit records, not the working tree.
        let source = if staged && !full {
            git::staged_content(root, rel)?
        } else {
            read_bounded_source(&root.join(rel))
        };
        match source {
            Some(source) => loaded.push((rel.clone(), source)),
            None => warn_unread_source(root, rel),
        }
    }

    let ast_results = analyze_files_parallel(&loaded, config);
    let (compiled_rules, broken_rules) = load_enforceable_rules(root);
    let mut errors = 0usize;
    for broken in &broken_rules {
        errors += 1;
        println!("  {} ratchet rule not enforced: {broken}", ui::error_badge());
    }

    for ((rel, source), ast_res) in loaded.iter().zip(ast_results) {
        match ast_res {
            Ok(facts) => {
                let mut diagnostics = facts.diagnostics;
                retain_new_code_findings(rel, &mut diagnostics, Some(changes));
                print_diagnostics(&diagnostics, &mut errors);
            }
            // One file the analyser cannot handle fails on its own; the others are still checked.
            Err(err) => {
                errors += 1;
                println!("  {} {}: {err:#}", ui::error_badge(), ui::cyan(rel));
            }
        }
        if !compiled_rules.is_empty() {
            let rule_diags = evaluate_compiled(&compiled_rules, rel, source);
            print_diagnostics(&rule_diags, &mut errors);
        }
    }
    run_tampering_and_sonar(scan, &loaded, &mut errors)?;
    print_diagnostics(&docs::diagnostics(root, config, changed), &mut errors);
    if !added_lines.is_empty() {
        let repo_files: Vec<String> =
            collect_source_files(root).into_iter().map(|(_, rel)| rel).collect();
        let duplicates =
            check_added_duplication(root, &repo_files, added_lines, config.duplication_window());
        print_diagnostics(&duplicates, &mut errors);
    }
    Ok(errors)
}

fn run_tampering_and_sonar(
    scan: &Tier0Scan<'_>,
    loaded: &[(String, String)],
    errors: &mut usize,
) -> Result<()> {
    let Tier0Scan { root, config, changed, run_sonar, .. } = *scan;
    if changed.iter().any(|p| is_test_file(p) || p.ends_with(".rs")) {
        let diffs = scan.change.diffs(root)?;
        print_diagnostics(&check_test_files_tampering(&diffs, changed), errors);
        print_diagnostics(&check_inline_test_tampering(&diffs, changed), errors);
    }
    if run_sonar {
        for (rel, src) in loaded {
            let diags = check_cognitive_complexity(rel, src, config.sonar.cognitive_complexity_max);
            print_diagnostics(&diags, errors);
        }
    }
    Ok(())
}

const MAX_SOURCE_SCAN_BYTES: u64 = 2 * 1024 * 1024;

pub(crate) fn read_bounded_source(path: &Path) -> Option<String> {
    read_source(path, MAX_SOURCE_SCAN_BYTES)
}

/// Says that a code file was left out of Tier 0: silence would read as a clean file.
fn warn_unread_source(root: &Path, rel: &str) {
    let path = root.join(rel);
    let oversize =
        fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() > MAX_SOURCE_SCAN_BYTES);
    if oversize && detect_language(&path) != Language::Other {
        println!(
            "  {} {} is larger than 2 MB: Tier 0 did not analyse it",
            ui::warn_badge(),
            ui::cyan(rel)
        );
    }
}

fn print_diagnostics(diagnostics: &[Diagnostic], errors: &mut usize) {
    for diag in diagnostics {
        let badge = match diag.severity {
            Severity::Error => {
                *errors += 1;
                ui::error_badge()
            }
            Severity::Warning => ui::warn_badge(),
            Severity::Info => ui::info_badge(),
        };
        println!(
            "  {badge} {}:{}:{} {} {}",
            ui::cyan(&diag.file),
            diag.line,
            diag.column,
            ui::dim(&format!("[{}]", diag.rule)),
            diag.message
        );
    }
}
