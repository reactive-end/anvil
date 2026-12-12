---
type: Code Module
title: pins
description: Constraints the person pins for a repository; SessionStart puts them back in front of every new or compacted session.
status: draft
generated:
  by: anvil/0.13.2
  at: "2026-12-12T23:05:22.236Z"
sources:
  - id: pins.rs
    resource: "../../../../crates/anvil-core/src/pins.rs"
    title: crates/anvil-core/src/pins.rs
    last_modified: "2026-12-12T18:55:10-04:00"
x-anvil-paths:
  - crates/anvil-core/src/pins.rs
x-anvil-synced-commit: 19f42e6553a9
---

# Purpose

What the person says early in a conversation fades once it is compacted. A pin keeps a constraint for the repository and puts it back in front of every new or compacted session.

# Responsibilities

- `add` (no duplicates, at most 20, the oldest dropped), `list` (oldest first), `remove` (one by number or all), in `.harness/.state/pins.json`, which Git ignores.
- Not responsible for delivering them: the `SessionStart` hook in `anvil-cli` does.

# Public interface

<!-- anvil:outline:start -->
- `constant` `MAX_PINS` - `crates/anvil-core/src/pins.rs:14`
- `class` `Pin` - `crates/anvil-core/src/pins.rs:18`
- `function` `list` - `crates/anvil-core/src/pins.rs:28`
- `function` `add` - `crates/anvil-core/src/pins.rs:46`
- `function` `remove` - `crates/anvil-core/src/pins.rs:65`
<!-- anvil:outline:end -->

# Invariants

- Pins are local to the clone and never committed: they are the person's working constraints, not project rules.

# Dependencies

`fs_util::atomic_write`.

# Related

- [commands](../../anvil-cli/commands/overview.md) (`anvil pin` and the `SessionStart` hook).
