---
type: Code Module
title: analytics
description: "Graph analytics for `anvil graph`: community detection, god nodes, import cycles, a Markdown report, and a self-contained HTML visualization."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:44.460Z"
sources:
  - id: analytics
    resource: "../../../../crates/anvil-graph/src/analytics/"
    title: crates/anvil-graph/src/analytics/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: analytics.rs
    resource: "../../../../crates/anvil-graph/src/analytics.rs"
    title: crates/anvil-graph/src/analytics.rs
    last_modified: "2026-12-19T11:24:13-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/analytics/**
  - crates/anvil-graph/src/analytics.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 4088984b57877a26
---

# Purpose

The graph answers queries, but a codebase also needs an overview: where the hubs are, which modules form clusters, and which imports cycle.

# Responsibilities

- Communities, god nodes, and the Markdown report.
- `cycles`: file-level import and re-export cycles with an iterative Tarjan SCC.
- `export`: the static HTML visualization.

# Public interface

<!-- anvil:outline:start -->
- `class` `CommunitySummary` - `crates/anvil-graph/src/analytics.rs:19`
- `class` `GodNode` - `crates/anvil-graph/src/analytics.rs:27`
- `function` `detect_communities` - `crates/anvil-graph/src/analytics.rs:37`
- `function` `find_god_nodes` - `crates/anvil-graph/src/analytics.rs:146`
- `function` `generate_report` - `crates/anvil-graph/src/analytics.rs:192`
- `function` `detect_cycles` - `crates/anvil-graph/src/analytics/cycles.rs:10`
- `function` `export_html` - `crates/anvil-graph/src/analytics/export.rs:11`
<!-- anvil:outline:end -->

# Invariants

- The analytics only read the graph; they never change it.
- God nodes exclude test files and count distinct resolved neighbors only, ignoring `Contains`, `UsesProp`, and unresolved `ext:` edges.
- Community detection ignores `Contains` and `UsesProp` edges and deduplicates undirected file pairs before label propagation.

# Dependencies

[model](../model/overview.md).

# Related

- [model](../model/overview.md)
- [impact](../impact/overview.md)
