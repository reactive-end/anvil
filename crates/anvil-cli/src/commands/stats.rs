//! `anvil stats`: inspect or reset local hook latency, cache hits, token savings, and rule hits.

use std::path::Path;

use anvil_core::circuit_breaker::CircuitBreaker;
use anvil_core::config::AnvilConfig;
use anvil_core::stats::{AnvilStats, QualityStats, load_stats, percentile_ms, reset_stats};
use anyhow::Result;

use crate::ui;

/// Executes `anvil stats [--reset] [--trajectories]`.
pub fn execute(root: &Path, reset: bool, trajectories: bool) -> Result<()> {
    if reset {
        reset_stats(root)?;
        println!("{}", ui::green("stats reset"));
        return Ok(());
    }

    ui::print_banner_if_tty("Telemetry & Token Savings");
    ui::print_section("Session Telemetry");

    let st = load_stats(root)?;
    let avg_ms =
        if st.hook_calls > 0 { st.total_hook_ms as f64 / st.hook_calls as f64 } else { 0.0 };
    let total_tokens_saved = st
        .tokens_saved_compressor
        .saturating_add(st.tokens_saved_symbol_read)
        .saturating_add(st.tokens_saved_outline)
        .saturating_add(st.tokens_saved_code_mode);

    println!("{}", ui::accent("anvil stats:"));
    ui::print_kv(
        "hooks:",
        &format!(
            "calls={} avg_ms={} total_ms={}",
            ui::cyan(&st.hook_calls.to_string()),
            ui::cyan(&format!("{avg_ms:.2}")),
            st.total_hook_ms
        ),
    );
    ui::print_kv("check_cache:", &format!("hits={}", ui::green(&st.check_cache_hits.to_string())));
    let code_mode_suffix = if st.code_mode_calls > 0 || trajectories {
        format!(", code_mode={}", st.tokens_saved_code_mode)
    } else {
        String::new()
    };
    ui::print_kv(
        "tokens_saved:",
        &format!(
            "total={} (compressor={}, symbol_read={}, outline={}{code_mode_suffix})",
            ui::green(&total_tokens_saved.to_string()),
            st.tokens_saved_compressor,
            st.tokens_saved_symbol_read,
            st.tokens_saved_outline,
        ),
    );
    ui::print_kv(
        "token_guard:",
        &format!(
            "blocks={} warnings={} tokens_avoided={}",
            ui::yellow(&st.token_guard_blocks.to_string()),
            st.token_guard_warnings,
            st.tokens_avoided_token_guard
        ),
    );
    print_effectiveness(&st);
    if trajectories {
        print_trajectory_section(root, &st);
    }
    print_top_rule_hits(&st);
    print_quality(&st.quality);
    Ok(())
}

/// Reports reach and reduction so savings can be judged against how often a layer is used.
fn print_effectiveness(st: &AnvilStats) {
    // Savings counted before raw totals were recorded can exceed them; a clamped 100% would hide
    // that the ratio is meaningless, so it is reported as unavailable instead.
    let reduction = match (st.tokens_raw_compressor, st.tokens_saved_compressor) {
        (0, _) => "n/a".to_owned(),
        (raw, saved) if saved > raw => {
            "n/a (savings predate raw totals; `anvil stats --reset` restarts them)".to_owned()
        }
        (raw, saved) => format!("{:.1}% (estimated)", saved as f64 * 100.0 / raw as f64),
    };
    ui::print_kv(
        "compressor:",
        &format!(
            "runs={} raw_tokens={} reduction={reduction}",
            st.compressor_runs, st.tokens_raw_compressor
        ),
    );
    ui::print_kv(
        "interventions:",
        &format!(
            "stop_blocks={} security_prompts={} rule_hits={} skill_shell_refusals={}",
            st.stop_blocks,
            st.security_prompts,
            st.rule_hits.values().sum::<u64>(),
            st.skill_shell_refusals
        ),
    );
    let turns = st.turns_by_model.values().sum::<u64>();
    let interrupts = st.interrupts.values().sum::<u64>();
    if turns + interrupts > 0 {
        ui::print_kv(
            "turns:",
            &format!(
                "finished={turns} interrupted={interrupts}{}{}",
                counted(" by_model=", &st.turns_by_model),
                counted(" interrupts=", &st.interrupts)
            ),
        );
    }
}

/// ` label=a:3,b:1` for a non-empty counter map, most frequent first; empty otherwise.
fn counted(label: &str, counts: &rustc_hash::FxHashMap<String, u64>) -> String {
    if counts.is_empty() {
        return String::new();
    }
    let mut entries: Vec<(&String, &u64)> = counts.iter().collect();
    entries.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let joined: Vec<String> = entries.iter().map(|(k, v)| format!("{k}:{v}")).collect();
    format!("{label}{}", joined.join(","))
}

fn print_top_rule_hits(st: &AnvilStats) {
    let mut rules: Vec<(&String, &u64)> = st.rule_hits.iter().collect();
    rules.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    if rules.is_empty() {
        return;
    }
    let max_hits = rules.first().map_or(1, |(_, c)| **c).max(1);
    ui::print_section("Top Rule Hits");
    if !ui::colors_enabled() {
        println!("  top_rule_hits:");
    }
    for (rule, count) in rules.into_iter().take(10) {
        let bar = ui::bar(*count, max_hits, 16);
        println!("    {:<24} {:>4}{bar}", ui::cyan(rule), count);
    }
}

fn print_trajectory_section(root: &Path, st: &AnvilStats) {
    let p50 = percentile_ms(&st.hook_latencies_ms, 50.0);
    let p95 = percentile_ms(&st.hook_latencies_ms, 95.0);
    ui::print_section("Trajectory & Latency");
    ui::print_kv(
        "latency:",
        &format!("p50={}ms p95={}ms (samples={})", p50, p95, st.hook_latencies_ms.len()),
    );
    ui::print_kv(
        "code_mode:",
        &format!("calls={} tokens_saved={}", st.code_mode_calls, st.tokens_saved_code_mode),
    );
    if let Ok(cfg) = AnvilConfig::load_or_default(root)
        && let Ok(cb) = CircuitBreaker::new(root, cfg.circuit_breaker_limit).status()
    {
        ui::print_kv("circuit:", &format!("{:?} (streak={})", cb.state, cb.consecutive_failures));
    }
}

/// Escape rate of `anvil check`: review findings that surfaced after a green check.
fn print_quality(quality: &QualityStats) {
    if quality.is_empty() {
        return;
    }
    ui::print_section("Quality");
    if !ui::colors_enabled() {
        println!("  quality:");
    }
    ui::print_kv(
        "checks:",
        &format!(
            "green={} red={}",
            ui::green(&quality.checks_passed.to_string()),
            quality.checks_failed
        ),
    );
    let rate = quality.escape_rate().map_or_else(
        || "n/a (no green check yet)".to_owned(),
        |rate| format!("{rate:.2} per green check"),
    );
    ui::print_kv(
        "review_findings:",
        &format!(
            "total={} after_green={} escape_rate={rate}",
            quality.findings,
            ui::yellow(&quality.findings_after_green.to_string())
        ),
    );
    for (category, count) in quality.top_categories(5) {
        println!("    {:<24} {count:>4}", ui::cyan(category));
    }
    for (category, count) in quality.ratchet_candidates() {
        println!(
            "  consider: anvil ratchet log --rule {category} ... ({count} findings after green)"
        );
    }
}
