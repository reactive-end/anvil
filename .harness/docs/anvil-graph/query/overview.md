---
type: Code Module
title: query
description: "Graph queries for agents: BM25 symbol search, file outlines, symbol reads by AST span, enclosing-symbol lookup, shortest paths, explanations, and origin tracing."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:45.906Z"
sources:
  - id: query
    resource: "../../../../crates/anvil-graph/src/query/"
    title: crates/anvil-graph/src/query/**
    last_modified: "2026-12-01T16:51:17-04:00"
  - id: query.rs
    resource: "../../../../crates/anvil-graph/src/query.rs"
    title: crates/anvil-graph/src/query.rs
    last_modified: "2026-12-19T11:24:13-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/query/**
  - crates/anvil-graph/src/query.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 65efa9486a774f25
---

# Purpose

Reading whole files wastes context; these queries return the symbol, outline, or path an agent needs within a token budget (`graph_query`, `graph_outline`, `graph_read_symbol`, `graph_path`, `graph_explain`, `graph_origin`).

# Responsibilities

- `query.rs`: token-scored BM25 search.
- `outline`: body-free file and directory outlines under a token budget.
- `symbol_read`: reads one symbol by its AST span.
- `enclosing`: maps a line to its innermost symbol and annotates grep results.
- `trace`: shortest paths and node explanations; `origin`: traces a symbol upstream through re-exports, inheritance, and barrels.

# Public interface

<!-- anvil:outline:start -->
- `class` `QueryHit` - `crates/anvil-graph/src/query.rs:22`
- `function` `query` - `crates/anvil-graph/src/query.rs:39`
- `function` `resolve_target_node` - `crates/anvil-graph/src/query.rs:174`
- `function` `symbol_kind_str` - `crates/anvil-graph/src/query.rs:287`
- `function` `enclosing_symbol` - `crates/anvil-graph/src/query/enclosing.rs:11`
- `function` `symbol_label` - `crates/anvil-graph/src/query/enclosing.rs:21`
- `function` `annotate_grep_report` - `crates/anvil-graph/src/query/enclosing.rs:38`
- `class` `OriginResult` - `crates/anvil-graph/src/query/origin.rs:13`
- `function` `find_origin` - `crates/anvil-graph/src/query/origin.rs:23`
- `class` `OutlineSymbol` - `crates/anvil-graph/src/query/outline.rs:15`
- `class` `FileOutline` - `crates/anvil-graph/src/query/outline.rs:26`
- `class` `RepoOutline` - `crates/anvil-graph/src/query/outline.rs:34`
- `function` `outline` - `crates/anvil-graph/src/query/outline.rs:42`
- `class` `SymbolSlice` - `crates/anvil-graph/src/query/symbol_read.rs:19`
- `function` `read_symbol` - `crates/anvil-graph/src/query/symbol_read.rs:32`
- `class` `PathStep` - `crates/anvil-graph/src/query/trace.rs:15`
- `class` `PathResult` - `crates/anvil-graph/src/query/trace.rs:24`
- `class` `NeighborEdge` - `crates/anvil-graph/src/query/trace.rs:32`
- `class` `ExplainResult` - `crates/anvil-graph/src/query/trace.rs:45`
- `function` `shortest_path` - `crates/anvil-graph/src/query/trace.rs:54`
- `function` `explain` - `crates/anvil-graph/src/query/trace.rs:121`
<!-- anvil:outline:end -->

# Invariants

- Queries only read the graph.
- `resolve_target_node` also matches `NodeKind::Semantic` nodes by label, so `explain` accepts route labels such as `GET /tasks/:param/route` without requiring the `route:` prefix.
- `read_symbol` takes a node id, `file::symbol`, a bare name, or the qualified name `search` prints (`Class.method`, also `Class::method`); exported symbols win ties.

# Dependencies

[model](../model/overview.md), the `CodeGraphEngine`, and `anvil-core`.

# Related

- [model](../model/overview.md)
- [search_cascade](../../anvil-mcp/search_cascade/overview.md)
