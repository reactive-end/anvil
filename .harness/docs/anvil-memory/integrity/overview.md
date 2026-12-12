---
type: Code Module
title: integrity
description: "Source quotes that mark a memory stale once its code changes, and tombstones that keep a forgotten memory from coming back."
status: draft
generated:
  by: anvil/0.13.2
  at: "2026-12-12T23:05:22.572Z"
sources:
  - id: quotes.rs
    resource: "../../../../crates/anvil-memory/src/quotes.rs"
    title: crates/anvil-memory/src/quotes.rs
    last_modified: "2026-12-12T18:55:10-04:00"
  - id: tombstones.rs
    resource: "../../../../crates/anvil-memory/src/tombstones.rs"
    title: crates/anvil-memory/src/tombstones.rs
    last_modified: "2026-12-12T18:55:10-04:00"
x-anvil-paths:
  - crates/anvil-memory/src/quotes.rs
  - crates/anvil-memory/src/tombstones.rs
x-anvil-synced-commit: 19f42e6553a9
---

# Purpose

Memories written by agents can be wrong, outdated or planted, and a forgotten one can come back from another clone's chunks. Quotes tie a memory to the code it describes; tombstones keep a forgotten memory forgotten.

# Responsibilities

- `quotes`: `broken_quote` checks each `{file, text}` quote against the file (whitespace runs ignored) and says which quote no longer holds or which file is gone; the engine marks the memory stale with that reason when it is read.
- `tombstones`: `append` writes one record per key (id and topic key) with when, why and who; `load` reads them; `apply` deletes the observations each one covers that were not saved again after it.

# Public interface

<!-- anvil:outline:start -->
- `function` `broken_quote` - `crates/anvil-memory/src/quotes.rs:9`
- `class` `Tombstone` - `crates/anvil-memory/src/tombstones.rs:16`
- `function` `path` - `crates/anvil-memory/src/tombstones.rs:25`
- `function` `append` - `crates/anvil-memory/src/tombstones.rs:30`
- `function` `load` - `crates/anvil-memory/src/tombstones.rs:60`
- `function` `apply` - `crates/anvil-memory/src/tombstones.rs:67`
<!-- anvil:outline:end -->

# Invariants

- A quote is checked on every read of the full memory, never on search hits, so searching stays cheap.
- A tombstone only removes versions saved before it: saving the topic again later brings it back on purpose.

# Dependencies

`rusqlite` for `apply`; the engine in `lib.rs` calls both.

# Related

- [store](../store/overview.md), which keeps the `quotes` column and runs `forget`.
