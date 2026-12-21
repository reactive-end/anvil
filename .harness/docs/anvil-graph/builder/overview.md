---
type: Code Module
title: builder
description: Builds the code graph of a whole repository in parallel and applies O(1) incremental updates when a file changes.
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:44.971Z"
sources:
  - id: builder
    resource: "../../../../crates/anvil-graph/src/builder/"
    title: crates/anvil-graph/src/builder/**
    last_modified: "2026-12-19T11:24:13-04:00"
  - id: builder.rs
    resource: "../../../../crates/anvil-graph/src/builder.rs"
    title: crates/anvil-graph/src/builder.rs
    last_modified: "2026-12-19T11:24:13-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/builder/**
  - crates/anvil-graph/src/builder.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: a6c6676db530c4fb
---

# Purpose

The graph must be current after every edit; a full parallel build plus cheap per-file updates keeps it so without rebuilding.

# Responsibilities

- `builder.rs`: the parallel full build (`ignore` + `rayon`) and incremental updates.
- `collect`: the walk of source files and `is_indexable`, the same rules for one file: hidden paths, always-skipped and output folders, and `.gitignore`, `.ignore`, and `.git/info/exclude` (applied in folders that are not git repositories too). A per-file update of a file the walk would skip removes it from the graph instead of indexing it.
- `walker`: per-file AST indexing with `u32` slot reuse.
- `remove`: file removal and slot tombstoning.

# Public interface

<!-- anvil:outline:start -->
- `class` `IncrementalStats` - `crates/anvil-graph/src/builder.rs:23`
- `function` `build_full` - `crates/anvil-graph/src/builder.rs:36`
- `function` `update_file` - `crates/anvil-graph/src/builder.rs:79`
- `function` `update_incremental` - `crates/anvil-graph/src/builder.rs:197`
- `function` `collect_source_files` - `crates/anvil-graph/src/builder/collect.rs:68`
- `function` `is_indexable` - `crates/anvil-graph/src/builder/collect.rs:94`
- `function` `is_supported_source` - `crates/anvil-graph/src/builder/collect.rs:149`
- `function` `remove_file_incremental` - `crates/anvil-graph/src/builder/remove.rs:7`
- `function` `finalize_unused_slots` - `crates/anvil-graph/src/builder/remove.rs:91`
- `constant` `MAX_FILE_BYTES` - `crates/anvil-graph/src/builder/walker.rs:19`
- `class` `ExtractedFile` - `crates/anvil-graph/src/builder/walker.rs:21`
- `function` `file_stat_from_meta` - `crates/anvil-graph/src/builder/walker.rs:27`
- `function` `extract_one` - `crates/anvil-graph/src/builder/walker.rs:37`
- `function` `extract_from_bytes` - `crates/anvil-graph/src/builder/walker.rs:51`
- `function` `insert_file_facts` - `crates/anvil-graph/src/builder/walker.rs:70`
- `function` `push_resolved_edges` - `crates/anvil-graph/src/builder/walker.rs:163`
<!-- anvil:outline:end -->

# Invariants

- Ignored files never enter the graph, whichever path indexes them (full build, incremental scan, or a per-file update after an edit).
- A file is decoded with `decode_source` (Latin-1 and UTF-16 included), but its recorded hash is of
  the bytes on disk, which is what an incremental scan compares.
- Removed files leave tombstoned slots that are reused, so node ids of other files do not move.
- Incremental file removal detaches incoming `ExposesRoute` edges (`route_nid -> file_nid`) from both `reverse_adj` and the route node's `forward_adj`, keeping virtual `route:` nodes alive so surviving callers stay connected when routes shift lines or are re-emitted.

# Dependencies

The extractors of `anvil-ast`, the [resolvers](../resolvers/overview.md), [model](../model/overview.md), and `anvil-core`.

# Related

- [resolvers](../resolvers/overview.md)
- [model](../model/overview.md)
- [extractors](../../anvil-ast/extractors/overview.md)
