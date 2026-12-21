//! `anvil check`: diff-classified Tier 0 / Tier 1 / Tier 2 verification.

mod api_tier;
pub mod commit_msg;
mod docs;
mod tier1;
mod tier2;
mod verdict;

use std::fs;
use std::path::Path;

use anvil_ast::rules::retain_new_code_findings;
use anvil_ast::{analyze_files_parallel, detect_language};
use anvil_core::config::AnvilConfig;
use anvil_core::diff_classifier::{ChangedFile, DiffClassification, classify_files};
use anvil_core::duplication::check_added_duplication;
use anvil_core::fs_util::read_source;
use anvil_core::git::{self, DiffScope, LineChanges};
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
use rustc_hash::FxHashSet;

use crate::commands::ExitCodeError;
use crate::ui;
use tier1::{Tier1Options, Tier1Outcome, run_tier1};

/// Options for `anvil check`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CheckOptions {
    pub full: bool,
    pub tier_override: Option<u8>,
    pub no_tests: bool,
    pub no_cache: bool,
    pub staged: bool,
    pub sonar: bool,
    pub no_sonar: bool,
    /// Accept a change that a tool the project uses could not verify on this machine.
    pub allow_unverified: bool,
}

/// Executes `anvil check [--full] [--tier 0|1|2] [--no-tests] [--no-cache] [--staged] [--sonar] [--no-sonar] [--allow-unverified]`.
///
/// A non-empty `scope` limits the check to changes inside those files or directories.
pub fn execute(root: &Path, opts: CheckOptions, scope: &[String]) -> Result<()> {
    ui::print_banner_if_tty("Tiered Verification Pipeline");
    let config = AnvilConfig::load_or_default(root)?;
    let run_sonar = wants_sonar(&config, opts);
    let keep = |path: &str| scope.is_empty() || scope_allows(scope, path);
    let (changed_paths, added_paths, classification) = if opts.staged {
        classify_staged_diff(root, &keep)
    } else {
        classify_repo_diff(root, &keep)
    }
    .map_err(git_unavailable)?;
    let mut changes = git::line_changes(root, opts.staged).map_err(git_unavailable)?;
    changes.added.retain(|path, _| keep(path));
    changes.removed_at.retain(|path, _| keep(path));
    let base_tier = resolve_tier(opts.full, opts.tier_override, classification.minimum_tier);
    let raise = api_tier::raises_to_tier2(&config, opts.tier_override, base_tier, &changed_paths);
    let effective_tier = if raise.is_some() { Tier::Tier2 } else { base_tier };

    println!(
        "{} category={} tier={} changed={} skip_logic_tests={}",
        ui::accent("anvil check:"),
        ui::cyan(&format!("{:?}", classification.primary_category)),
        ui::bold(&format!("{effective_tier:?}")),
        ui::cyan(&changed_paths.len().to_string()),
        classification.skip_logic_tests
    );
    if let Some(why) = raise {
        println!("  tier raised to Tier2: {why} (--tier 0|1 opts out)");
    }

    let tier0_errors = run_timed_tier0(root, &config, &changed_paths, opts, run_sonar, &changes)?;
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

fn wants_sonar(config: &AnvilConfig, opts: CheckOptions) -> bool {
    let enabled = config.sonar.enabled || config.subrepos.iter().any(|s| s.sonar_enabled);
    (enabled || opts.sonar) && !opts.no_sonar
}

fn run_timed_tier0(
    root: &Path,
    config: &AnvilConfig,
    changed: &[String],
    opts: CheckOptions,
    run_sonar: bool,
    changes: &LineChanges,
) -> Result<usize> {
    let started = std::time::Instant::now();
    let errors = run_tier0(root, config, changed, opts.full, opts.staged, run_sonar, changes)?;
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

fn classify_repo_diff(root: &Path, keep: &dyn Fn(&str) -> bool) -> Result<ClassifiedDiff> {
    let status = git::working_tree_status(root)?;
    let mut unique = FxHashSet::default();
    let mut paths = Vec::new();
    for p in
        status.added.iter().chain(&status.modified).chain(&status.deleted).chain(&status.untracked)
    {
        if keep(p) && unique.insert(p.clone()) {
            paths.push(p.clone());
        }
    }
    paths.sort();

    let mut added_set = FxHashSet::default();
    let mut added_paths = Vec::new();
    for p in status.added.iter().chain(&status.untracked).filter(|p| keep(p)) {
        let norm = CodeGraph::normalize_rel_path(p);
        if added_set.insert(norm.clone()) {
            added_paths.push(norm);
        }
    }

    let diffs = git::batched_working_tree_diffs(root)?;
    let changed: Vec<ChangedFile> = paths
        .iter()
        .map(|p| match diffs.get(p) {
            Some(hunks) if !hunks.is_empty() => ChangedFile::with_hunks(p, hunks.clone()),
            _ => ChangedFile::from_path(p),
        })
        .collect();
    let classification = classify_files(&changed);
    Ok((paths, added_paths, classification))
}

fn classify_staged_diff(root: &Path, keep: &dyn Fn(&str) -> bool) -> Result<ClassifiedDiff> {
    let mut paths = git::changed_files(root, DiffScope::Staged)?;
    paths.retain(|p| keep(p));
    paths.sort();
    paths.dedup();
    let diffs = git::batched_staged_diffs(root)?;
    let changed: Vec<ChangedFile> = paths
        .iter()
        .map(|p| match diffs.get(p) {
            Some(hunks) if !hunks.is_empty() => ChangedFile::with_hunks(p, hunks.clone()),
            _ => ChangedFile::from_path(p),
        })
        .collect();
    let classification = classify_files(&changed);
    let added = git::working_tree_status(root)?.added;
    let added_paths = added
        .iter()
        .filter(|p| paths.contains(p))
        .map(|p| CodeGraph::normalize_rel_path(p))
        .collect();
    Ok((paths, added_paths, classification))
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

fn run_tier0(
    root: &Path,
    config: &AnvilConfig,
    changed: &[String],
    full: bool,
    staged: bool,
    run_sonar: bool,
    changes: &LineChanges,
) -> Result<usize> {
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
    run_tampering_and_sonar(root, config, changed, staged, run_sonar, &loaded, &mut errors)?;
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
    root: &Path,
    config: &AnvilConfig,
    changed: &[String],
    staged: bool,
    run_sonar: bool,
    loaded: &[(String, String)],
    errors: &mut usize,
) -> Result<()> {
    if changed.iter().any(|p| is_test_file(p) || p.ends_with(".rs")) {
        let diffs =
            if staged { git::batched_staged_diffs(root)? } else { git::pending_diffs(root)? };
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
