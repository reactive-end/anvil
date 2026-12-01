---
type: Code Module
title: stats
description: "Telemetry for `anvil stats`: lock-free JSONL appends compacted into `.harness/.state/stats.json`, including the escape rate of review findings after a green check."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:21.051Z"
sources:
  - id: stats
    resource: "../../../../crates/anvil-core/src/stats/"
    title: crates/anvil-core/src/stats/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: stats.rs
    resource: "../../../../crates/anvil-core/src/stats.rs"
    title: crates/anvil-core/src/stats.rs
    last_modified: "2026-11-30T02:19:14-04:00"
x-anvil-paths:
  - crates/anvil-core/src/stats/**
  - crates/anvil-core/src/stats.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Token savings, check timings, and review escapes show whether the harness helps; recording them must never slow down or block the command that produces them.

# Responsibilities

- Appends events to a JSONL file and compacts them periodically.
- `quality`: escape rate, the review findings recorded after `anvil check` was green, per category.

# Public interface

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

# Invariants

- Appending an event takes no lock; a failed compaction never fails the event that triggered it.

# Dependencies

[fs_util](../fs_util/overview.md).

# Related

- [fs_util](../fs_util/overview.md)
- [review_gate](../review_gate/overview.md)
