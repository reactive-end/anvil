---
type: Code Module
title: graphify_compat
description: "Optional read-only overlay that ingests Graphify's semantic `concept` and `rationale` nodes and hyperedges from `graphify-out/graph.json`."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:22.962Z"
sources:
  - id: graphify_compat
    resource: "../../../../crates/anvil-graph/src/graphify_compat/"
    title: crates/anvil-graph/src/graphify_compat/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: graphify_compat.rs
    resource: "../../../../crates/anvil-graph/src/graphify_compat.rs"
    title: crates/anvil-graph/src/graphify_compat.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/graphify_compat/**
  - crates/anvil-graph/src/graphify_compat.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Repositories already analysed with Graphify carry semantic nodes Anvil's AST graph does not produce; the overlay adds them to queries without depending on Graphify.

# Responsibilities

- Reads `graphify-out/graph.json` and adds its concept and rationale nodes.
- `hyperedges`: the NetworkX hyperedges.

# Public interface

<!-- anvil:outline:start -->
- `class` `OverlayStats` - `crates/anvil-graph/src/graphify_compat.rs:17`
- `function` `load_graphify_overlay` - `crates/anvil-graph/src/graphify_compat.rs:59`
- `function` `find_matching_file_node` - `crates/anvil-graph/src/graphify_compat.rs:158`
- `class` `RawHyperedge` - `crates/anvil-graph/src/graphify_compat/hyperedges.rs:10`
- `function` `ingest_hyperedges` - `crates/anvil-graph/src/graphify_compat/hyperedges.rs:20`
<!-- anvil:outline:end -->

# Invariants

- The overlay is read-only and optional: without the file, nothing changes.

# Dependencies

[model](../model/overview.md).

# Related

- [model](../model/overview.md)
