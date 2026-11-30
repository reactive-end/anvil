---
type: Code Module
title: stats
description: "2 source files, 25 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:31:44.121Z"
x-anvil-paths:
  - crates/anvil-core/src/stats/**
  - crates/anvil-core/src/stats.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 34a87b2e20832713
---
# stats

## Purpose

2 source files, 25 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `AnvilStats` - `crates/anvil-core/src/stats.rs:28`
- `class` `StatsEvent` - `crates/anvil-core/src/stats.rs:51`
- `function` `percentile_ms` - `crates/anvil-core/src/stats.rs:101`
- `function` `estimate_tokens` - `crates/anvil-core/src/stats.rs:114`
- `function` `record_event` - `crates/anvil-core/src/stats.rs:119`
- `function` `load_stats` - `crates/anvil-core/src/stats.rs:142`
- `function` `reset_stats` - `crates/anvil-core/src/stats.rs:155`
- `constant` `RATCHET_HINT_THRESHOLD` - `crates/anvil-core/src/stats/quality.rs:15`
- `constant` `SEVERITIES` - `crates/anvil-core/src/stats/quality.rs:17`
- `constant` `SOURCES` - `crates/anvil-core/src/stats/quality.rs:19`
- `class` `CategoryStats` - `crates/anvil-core/src/stats/quality.rs:25`
- `class` `QualityStats` - `crates/anvil-core/src/stats/quality.rs:33`
- `method` `apply` - `crates/anvil-core/src/stats/quality.rs:45`
- `method` `is_empty` - `crates/anvil-core/src/stats/quality.rs:78`
- `method` `escape_rate` - `crates/anvil-core/src/stats/quality.rs:83`
- `method` `top_categories` - `crates/anvil-core/src/stats/quality.rs:89`
- `method` `ratchet_candidates` - `crates/anvil-core/src/stats/quality.rs:102`
- `class` `ReviewEntry` - `crates/anvil-core/src/stats/quality.rs:111`
- `class` `NewFinding` - `crates/anvil-core/src/stats/quality.rs:123`
- `class` `LoggedReview` - `crates/anvil-core/src/stats/quality.rs:133`
- `function` `validate_category` - `crates/anvil-core/src/stats/quality.rs:140`
- `function` `record_check_outcome` - `crates/anvil-core/src/stats/quality.rs:159`
- `function` `scope_key` - `crates/anvil-core/src/stats/quality.rs:170`
- `function` `log_review` - `crates/anvil-core/src/stats/quality.rs:194`
- `function` `list_reviews` - `crates/anvil-core/src/stats/quality.rs:229`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
