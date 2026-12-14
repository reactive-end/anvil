---
type: Code Module
title: scoped
description: "The user's global memory: machine-wide facts shared by every repository, merged into every read."
status: draft
generated:
  by: anvil/0.14.0
  at: "2026-12-14T13:53:14.975Z"
sources:
  - id: scoped.rs
    resource: "../../../../crates/anvil-memory/src/scoped.rs"
    title: crates/anvil-memory/src/scoped.rs
    last_modified: "2026-11-30T10:00:41-04:00"
x-anvil-paths:
  - crates/anvil-memory/src/scoped.rs
x-anvil-synced-commit: 9be4b643509a
x-anvil-synced-digest: 3fb57b924284b56a
---

# Purpose

Repository memory lives in `.harness/memory` and only reaches sessions in that repository. Facts about the machine or the person (an installed CLI or MCP server such as MCP Toolbox for Databases, a runtime location, working preferences) must reach every repository, so Anvil keeps a second, global memory in `~/.anvil/memory` (`$ANVIL_HOME/memory`). This module locates it and merges its hits with the repository's.

# Responsibilities

- `global_memory_dir()`: where the global memory lives (`None` without a home directory).
- `merge_hits(repo, global, limit)`: one ranked list from both scopes; global hits keep `ceil(limit/3)` slots (at least one) and a repository record wins over a global one with the same `topic_key`.
- Opening the engine (`MemoryEngine::open_global` to write, `open_global_existing` to read) lives in `lib.rs`; every record and hit an engine returns is tagged with its `MemoryScope`.
- `belongs_elsewhere(observation, view)`: a global record that names repository files (`related_files`, quotes) or a folder outside the reading repository's [boundary](../../anvil-core/isolation/overview.md) belongs to one project. `MemoryEngine::restrict_to(view)` (and `open_global_existing_in`) drops such records from searches, session context, and linked records, so a session never sees another project's memories; `get` by id still returns them.
- `project_bound_reason` and `kept_in_repo_note`: a `mem_save` with `scope: global` (CLI `--global`) that names repository files or another project's folder is saved to the repository instead, with a note saying why.
- Not responsible for sync to git: global chunks are never committed.

# Public interface

<!-- anvil:outline:start -->
- `function` `global_memory_dir` - `crates/anvil-memory/src/scoped.rs:11`
- `function` `belongs_elsewhere` - `crates/anvil-memory/src/scoped.rs:18`
- `function` `project_bound_reason` - `crates/anvil-memory/src/scoped.rs:36`
- `function` `kept_in_repo_note` - `crates/anvil-memory/src/scoped.rs:51`
- `function` `merge_hits` - `crates/anvil-memory/src/scoped.rs:60`
<!-- anvil:outline:end -->

# Invariants

- Reads never create the global memory: `open_global_existing` returns `None` unless `anvil.db` or `chunks/` exists.
- `scope` is serialized only for global records (`scope: global`), so repository chunks stay byte-identical to older versions.
- Every read path (MCP `mem_*`, `anvil mem`, session start, prompt assist, file recall) covers both scopes; writes go to the repository unless `scope: "global"` / `--global` is given.

# Dependencies

`anvil_core::user_config::anvil_dir()` for the per-user directory; the same `MemoryStore` and chunk format as repository memory.

# Related

- [store](../store/overview.md)
- [query](../query/overview.md)
