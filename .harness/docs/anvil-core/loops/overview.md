---
type: Code Module
title: loops
description: "Specs, state paths, traces and agent usage parsing of the unattended loops run by anvil loop."
status: draft
generated:
  by: anvil/0.13.2
  at: "2026-12-12T23:05:21.829Z"
sources:
  - id: loops.rs
    resource: "../../../../crates/anvil-core/src/loops.rs"
    title: crates/anvil-core/src/loops.rs
    last_modified: "2026-12-12T18:59:54-04:00"
x-anvil-paths:
  - crates/anvil-core/src/loops.rs
x-anvil-synced-commit: 19f42e6553a9
---

# Purpose

Scheduled and event-driven agent runs fail in known ways: they burn tokens, loop on the same failure, report success when the agent never ran. A loop spec makes the goal, the stop condition and the budgets explicit, and its trace shows what each iteration did.

# Responsibilities

- `LoopSpec`: goal, the agent's argument list (`{prompt}` becomes the prompt, otherwise it goes to stdin), the `done_when` shell check, an optional verifier and instructions, and the limits (iterations, minutes, cost, tokens, identical failures in a row); `agent_preset` gives `claude` and `codex`.
- Paths: the spec in `.harness/loops/<name>.json` (committed), state in `.harness/.state/loops/<name>/`, the `STOP` kill switch there.
- `TraceEntry` and `trace`: one line per iteration; `agent_usage` reads cost and tokens from an agent's JSON output or the last line of a JSON stream.
- Not responsible for running anything: `anvil-cli`'s `loops` command is the runner.

# Public interface

<!-- anvil:outline:start -->
_No exported symbols found._
<!-- anvil:outline:end -->

# Invariants

- Loop names are plain file names (letters, digits, `-`, `_`), so a name cannot reach outside the loops folder.
- A spec without a goal, an agent or a stop condition does not load.

# Dependencies

`fs_util::atomic_write` for the spec.

# Related

- [commands](../../anvil-cli/commands/overview.md), whose `loops` module runs them.
