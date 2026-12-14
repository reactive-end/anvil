---
type: Code Module
title: search_cascade
description: "The lookup cascade behind `anvil search`, the MCP `search` tool, and the PreToolUse search guard: code graph first, then the living docs, then grep only when needed."
status: draft
generated:
  by: anvil/0.13.2
  at: "2026-12-14T13:13:01.561Z"
sources:
  - id: search_cascade
    resource: "../../../../crates/anvil-mcp/src/search_cascade/"
    title: crates/anvil-mcp/src/search_cascade/**
    last_modified: "2026-11-27T15:50:37-04:00"
  - id: search_cascade.rs
    resource: "../../../../crates/anvil-mcp/src/search_cascade.rs"
    title: crates/anvil-mcp/src/search_cascade.rs
    last_modified: "2026-11-27T15:50:37-04:00"
x-anvil-paths:
  - crates/anvil-mcp/src/search_cascade/**
  - crates/anvil-mcp/src/search_cascade.rs
x-anvil-synced-commit: ef8723e38899
x-anvil-synced-digest: 3ba72991d04bd83b
---

# Purpose

Reading a symbol from the graph or a concept from the docs costs far less than grepping files, so every lookup tries those first.

# Responsibilities

- Runs the three stages and decides whether the code stage is needed.
- `literal`: recognizes queries that are clearly literal text symbol search cannot match.
- `render`: one block per stage within one shared token budget.

# Public interface

<!-- anvil:outline:start -->
- `constant` `DEFAULT_MAX_TOKENS` - `crates/anvil-mcp/src/search_cascade.rs:25`
- `constant` `GRAPH_LIMIT` - `crates/anvil-mcp/src/search_cascade.rs:27`
- `constant` `DOCS_LIMIT` - `crates/anvil-mcp/src/search_cascade.rs:29`
- `class` `CodeStage` - `crates/anvil-mcp/src/search_cascade.rs:40`
- `class` `CascadeOptions` - `crates/anvil-mcp/src/search_cascade.rs:52`
- `class` `Stage` - `crates/anvil-mcp/src/search_cascade.rs:74`
- `method` `as_str` - `crates/anvil-mcp/src/search_cascade.rs:82`
- `class` `Section` - `crates/anvil-mcp/src/search_cascade.rs:93`
- `class` `CodeSection` - `crates/anvil-mcp/src/search_cascade.rs:100`
- `class` `CascadeReport` - `crates/anvil-mcp/src/search_cascade.rs:108`
- `method` `found` - `crates/anvil-mcp/src/search_cascade.rs:122`
- `method` `nothing_to_search` - `crates/anvil-mcp/src/search_cascade.rs:127`
- `function` `cascade` - `crates/anvil-mcp/src/search_cascade.rs:133`
- `function` `cascade_with_graph` - `crates/anvil-mcp/src/search_cascade.rs:144`
- `class` `Literal` - `crates/anvil-mcp/src/search_cascade/literal.rs:11`
- `method` `parse` - `crates/anvil-mcp/src/search_cascade/literal.rs:20`
- `method` `is_literal` - `crates/anvil-mcp/src/search_cascade/literal.rs:36`
- `method` `looks_regex` - `crates/anvil-mcp/src/search_cascade/literal.rs:41`
- `function` `render` - `crates/anvil-mcp/src/search_cascade/render.rs:14`
- `function` `head_chars` - `crates/anvil-mcp/src/search_cascade/render.rs:43`
- `function` `next_step` - `crates/anvil-mcp/src/search_cascade/render.rs:49`
<!-- anvil:outline:end -->

# Invariants

- No stage builds anything; a missing graph or docs bundle is one line in its section, never an error.
- `cascade` re-indexes the files whose size or mtime changed since the graph was saved before it queries, and saves the result only when `graph.lock` frees within 300 ms (it also runs inside the `PreToolUse` hook). `cascade_with_graph` uses the graph it is given as is.
- The PreToolUse guard (`anvil-cli` `hook/search_guard`) records, per agent and turn, the words each agent looked up; a code search passes when all its words were looked up (equal, or one containing the other from four letters), else the cascade answers it once with a denial.

# Dependencies

`anvil-graph` (queries), `anvil-docs` (search), and `anvil-core` (grep).

# Related

- [query](../../anvil-graph/query/overview.md)
- [proxy](../proxy/overview.md)
