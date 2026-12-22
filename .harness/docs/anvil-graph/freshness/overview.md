---
type: Code Module
title: freshness
description: "Tells whether what a memory links to, its files and symbols, is still there and unchanged."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:20:31.327Z"
sources:
  - id: freshness.rs
    resource: "../../../../crates/anvil-graph/src/freshness.rs"
    title: crates/anvil-graph/src/freshness.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/freshness.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 2f23a6c2d78232fa
---

# Purpose

A memory rests on code that keeps changing. This module answers, for the files and symbols a memory links to, whether they are still there and still as they were indexed, so a memory the code has left behind is not trusted.

# Responsibilities

- Implements `SymbolFreshnessProvider` (from `anvil-core`) twice: for `CodeGraphEngine`, which knows the repository, and for `CodeGraph`, which knows only itself.
- The engine answers `Stale` when a linked file is missing on disk or a linked symbol is not in the graph, `NeedsVerification` when an indexed file differs from its indexed hash, and `Fresh` otherwise, with the reason.
- Not responsible for changing any memory: `anvil-memory`'s `staleness` applies the answer.

# Public interface

<!-- anvil:outline:start -->
_No exported symbols found._
<!-- anvil:outline:end -->

# Invariants

- With the engine, the disk decides whether a file exists. The graph holds only source code, so a manifest, a workflow, a document or a folder it does not index is fresh while it exists.
- Hashes are compared only for files the graph has.
- `CodeGraph` alone has no repository to look at, so it reports a file it does not hold as gone.
- The first problem found is the one reported: missing files, then missing symbols, then changed files.

# Dependencies

The graph model (`file_hashes`, `symbol_index`), `blake3` for the live hash, and the provider contract of `anvil-core`'s `traits`.

# Related

- [store](../../anvil-memory/store/overview.md), which keeps the state of each memory.
- [traits](../../anvil-core/traits/overview.md), which defines the provider and its states.
