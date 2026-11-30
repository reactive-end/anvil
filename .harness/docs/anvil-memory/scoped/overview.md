---
type: Code Module
title: scoped
description: "The user's global memory: machine-wide facts shared by every repository, merged into every read."
status: draft
generated:
  by: anvil/0.8.1
  at: "2026-11-30T13:44:38.168Z"
x-anvil-paths:
  - crates/anvil-memory/src/scoped.rs
x-anvil-synced-commit: 520381a454c3
x-anvil-synced-digest: 89fea6d06c83556a
---
# scoped

## Purpose

Repository memory lives in `.harness/memory` and only reaches sessions in that repository. Facts about the machine or the person (an installed CLI or MCP server such as MCP Toolbox for Databases, a runtime location, working preferences) must reach every repository, so Anvil keeps a second, global memory in `~/.anvil/memory` (`$ANVIL_HOME/memory`). This module locates it and merges its hits with the repository's.

## Responsibilities

- `global_memory_dir()`: where the global memory lives (`None` without a home directory).
- `merge_hits(repo, global, limit)`: one ranked list from both scopes; global hits keep `ceil(limit/3)` slots (at least one) and a repository record wins over a global one with the same `topic_key`.
- Opening the engine (`MemoryEngine::open_global` to write, `open_global_existing` to read) lives in `lib.rs`; every record and hit an engine returns is tagged with its `MemoryScope`.
- Not responsible for sync to git: global chunks are never committed.

## Public interface

<!-- anvil:outline:start -->
- `function` `global_memory_dir` - `crates/anvil-memory/src/scoped.rs:9`
- `function` `merge_hits` - `crates/anvil-memory/src/scoped.rs:16`
<!-- anvil:outline:end -->

## Invariants

- Reads never create the global memory: `open_global_existing` returns `None` unless `anvil.db` or `chunks/` exists.
- `scope` is serialized only for global records (`scope: global`), so repository chunks stay byte-identical to older versions.
- Every read path (MCP `mem_*`, `anvil mem`, session start, prompt assist, file recall) covers both scopes; writes go to the repository unless `scope: "global"` / `--global` is given.

## Dependencies

`anvil_core::user_config::anvil_dir()` for the per-user directory; the same `MemoryStore` and chunk format as repository memory.

## Related

- [store](../store/overview.md)
- [query](../query/overview.md)
