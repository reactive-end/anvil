//! Tier 1 blast-radius, content-addressed check cache, typecheck, and targeted test runner.

use std::path::Path;

use anvil_core::check_cache::{self, CachedTier1};
use anvil_core::config::AnvilConfig;
use anvil_core::diff_classifier::DiffClassification;
use anvil_core::git::AddedLines;
use anvil_core::stats::{StatsEvent, record_event};
use anvil_core::traits::{CompressedOutput, SkipReason};
use anvil_graph::CodeGraphEngine;
use anvil_graph::impact::BlastRadiusReport;
use anyhow::Result;
use chrono::Utc;

use super::failures::Failures;
use crate::ui;

#[derive(Clone, Copy)]
pub(super) struct Tier1Options<'a> {
    pub full: bool,
    pub no_tests: bool,
    pub no_cache: bool,
    pub tier0_passed: bool,
    /// The commit failed tests are also run on (`--against-base`).
    pub base: Option<&'a str>,
}

/// What Tier 1 found out about the change.
#[derive(Debug, Default)]
pub(super) struct Tier1Outcome {
    pub failed: bool,
    /// Tools the project uses that could not run here, so what they check is unknown.
    pub missing: Vec<String>,
    /// A typechecker or a test suite judged the change (or it needs neither).
    pub verified: bool,
}

impl Tier1Outcome {
    fn settled(failed: bool) -> Self {
        Self { failed, missing: Vec::new(), verified: true }
    }

    /// Prints the results of one kind of tool and takes them into account.
    fn absorb(&mut self, kind: &str, outputs: &[CompressedOutput]) {
        self.failed |= report_compressed(kind, outputs);
        self.verified |= outputs.iter().any(|out| out.skip.is_none());
        let owed = outputs.iter().filter(|out| out.skip == Some(SkipReason::ToolMissing));
        self.missing.extend(owed.map(|out| out.tool.clone()));
    }
}

pub(super) fn run_tier1(
    root: &Path,
    config: &AnvilConfig,
    changed: &[String],
    added_paths: &[String],
    added_lines: &AddedLines,
    classification: &DiffClassification,
    opts: Tier1Options<'_>,
) -> Result<Tier1Outcome> {
    let engine = CodeGraphEngine::load_or_build(root, config.clone())?;
    let blast = engine.blast_radius(changed, 2);
    print_blast_summary(&blast);
    let unused_new_code = print_overengineering_findings(&engine, added_paths, added_lines);
    if !opts.full && classification.skip_logic_tests {
        println!(
            "  {} {}",
            ui::cyan("[Tier 1]"),
            ui::dim("style/docs-only diff: skipping logic typecheck/test suites")
        );
        return Ok(Tier1Outcome::settled(unused_new_code));
    }

    let (tc_scope, cache_scope) = build_tier1_scopes(&blast);
    let boundary_scope: &[String] = if opts.full { &[] } else { changed };
    let boundary_diags = engine.check_boundaries(boundary_scope);
    let boundaries_failed = print_boundary_diagnostics(&boundary_diags) || unused_new_code;
    let salt = format!(
        "full={};no_tests={};stacks={:?};boundaries={};cycles={}",
        opts.full,
        opts.no_tests,
        config.stacks,
        config.boundaries.len(),
        config.forbid_import_cycles
    );
    let subrepo_paths: Vec<String> = config.subrepos.iter().map(|s| s.path.clone()).collect();
    let cache_key =
        check_cache::compute_scope_key_with_subrepos(root, &cache_scope, &subrepo_paths, &salt)
            .ok();
    if !boundaries_failed && !opts.no_cache && try_tier1_cache_hit(root, cache_key.as_deref()) {
        return Ok(Tier1Outcome::settled(false));
    }

    let mut outcome = Tier1Outcome { failed: boundaries_failed, ..Tier1Outcome::default() };
    outcome.absorb("typecheck", &engine.run_impacted_typecheck(&tc_scope)?);
    if !opts.no_tests && !blast.related_tests.is_empty() {
        let judge = Failures { root, config, code: cache_key.as_deref(), base: opts.base };
        for run in engine.run_test_groups(&blast.related_tests)? {
            let failed_so_far = outcome.failed;
            outcome.absorb("test", &run.outputs);
            if run.failed() && !judge.count_against_the_change(&run)? {
                outcome.failed = failed_so_far;
            }
        }
    }
    // A pass where something could not run proves too little to be cached.
    if !outcome.failed && outcome.verified && outcome.missing.is_empty() && opts.tier0_passed {
        store_tier1_cache(root, cache_key.as_deref());
    }
    Ok(outcome)
}

fn print_boundary_diagnostics(diags: &[anvil_core::traits::Diagnostic]) -> bool {
    for d in diags {
        println!("  {} [{}] {}:{} — {}", ui::error_badge(), d.rule, d.file, d.line, d.message);
    }
    !diags.is_empty()
}

fn print_blast_summary(blast: &BlastRadiusReport) {
    println!(
        "  {} blast_radius: {} impacted, {} related test(s) {}",
        ui::cyan("[Tier 1]"),
        ui::bold(&blast.impacted_files.len().to_string()),
        ui::bold(&blast.related_tests.len().to_string()),
        ui::dim(&format!("({:.2}ms)", blast.elapsed_ms))
    );
}

/// Prints each unused-new-code finding as an error and returns `true` when there is any.
fn print_overengineering_findings(
    engine: &CodeGraphEngine,
    added_paths: &[String],
    added_lines: &AddedLines,
) -> bool {
    let report = engine.check_overengineering(added_paths, added_lines);
    for finding in &report.findings {
        println!(
            "  {} [{}] {}:{} — {}\n      {}",
            ui::error_badge(),
            finding.rule,
            finding.file,
            finding.line,
            finding.message,
            finding.suggestion
        );
    }
    report.flagged
}

fn build_tier1_scopes(blast: &BlastRadiusReport) -> (Vec<String>, Vec<String>) {
    let mut tc_scope = blast.changed_files.clone();
    for item in &blast.impacted_files {
        if !tc_scope.contains(&item.file) {
            tc_scope.push(item.file.clone());
        }
    }
    let mut cache_scope = tc_scope.clone();
    for test in &blast.related_tests {
        if !cache_scope.contains(test) {
            cache_scope.push(test.clone());
        }
    }
    (tc_scope, cache_scope)
}

fn try_tier1_cache_hit(root: &Path, cache_key: Option<&str>) -> bool {
    let Some(key) = cache_key else {
        return false;
    };
    if matches!(check_cache::lookup(root, key), Ok(Some(entry)) if entry.passed) {
        println!("  {} {}", ui::cyan("[Tier 1]"), ui::green("PASS (cached)"));
        let _ = record_event(root, StatsEvent::CheckCacheHit);
        return true;
    }
    false
}

fn store_tier1_cache(root: &Path, cache_key: Option<&str>) {
    let Some(key) = cache_key else {
        return;
    };
    let entry = CachedTier1 {
        key: key.to_owned(),
        passed: true,
        summary: "Tier 1 PASS".to_owned(),
        recorded_at: Utc::now(),
    };
    let _ = check_cache::store(root, entry);
}

fn report_compressed(kind: &str, outputs: &[CompressedOutput]) -> bool {
    let mut failed = false;
    for out in outputs {
        let tag = ui::dim(&format!("[{kind}:{}] ", out.tool));
        if out.skip.is_some() {
            println!("  {tag}{}", ui::yellow(&out.summary));
        } else if out.passed {
            println!("  {tag}{}", ui::green(&out.summary));
        } else {
            failed = true;
            println!("  {tag}{}", ui::red(&out.summary));
            for line in &out.lines {
                println!("    {}", ui::red(line));
            }
        }
    }
    failed
}
