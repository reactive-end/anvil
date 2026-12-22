---
type: Code Module
title: loops
description: "Specs, state paths, traces and agent usage parsing of the unattended loops run by anvil loop."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:11.423Z"
sources:
  - id: loops.rs
    resource: "../../../../crates/anvil-core/src/loops.rs"
    title: crates/anvil-core/src/loops.rs
    last_modified: "2026-12-12T18:59:54-04:00"
x-anvil-paths:
  - crates/anvil-core/src/loops.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 2195d51f6f43e82d
---

# Purpose

Scheduled and event-driven agent runs fail in known ways: they burn tokens, loop on the same failure, report success when the agent never ran. A loop spec makes the goal, the stop condition and the budgets explicit, and its trace shows what each iteration did.

# Responsibilities

- `LoopSpec`: goal, the agent's argument list (`{prompt}` becomes the prompt, otherwise it goes to stdin), the `done_when` shell check, an optional verifier and instructions, and the limits (iterations, minutes, cost, tokens, identical failures in a row); `agent_preset` gives `claude` and `codex`.
- Paths: the spec in `.harness/loops/<name>.json` (committed), state in `.harness/.state/loops/<name>/`, the `STOP` kill switch there.
- `TraceEntry` and `trace`: one line per iteration; `agent_usage` reads cost and tokens from an agent's JSON output or the last line of a JSON stream.
- `agent_report`: the lines of the agent's closing message that open with `ANVIL-BLOCKED:` (only a
  person can clear the way, so the loop ends) or `ANVIL-NOTE:` (told to the next iteration and to the
  person). They travel in the text the agent prints, so they need no tool or permission.
- Not responsible for running anything: `anvil-cli`'s `loops` command is the runner.

# Public interface

<!-- anvil:outline:start -->
- `class` `LoopSpec` - `crates/anvil-core/src/loops.rs:16`
- `function` `agent_preset` - `crates/anvil-core/src/loops.rs:56`
- `class` `LoopEnd` - `crates/anvil-core/src/loops.rs:68`
- `method` `as_str` - `crates/anvil-core/src/loops.rs:86`
- `class` `TraceEntry` - `crates/anvil-core/src/loops.rs:101`
- `constant` `BLOCKED_MARK` - `crates/anvil-core/src/loops.rs:120`
- `constant` `NOTE_MARK` - `crates/anvil-core/src/loops.rs:122`
- `class` `AgentReport` - `crates/anvil-core/src/loops.rs:130`
- `function` `spec_path` - `crates/anvil-core/src/loops.rs:138`
- `function` `state_dir` - `crates/anvil-core/src/loops.rs:143`
- `function` `stop_file` - `crates/anvil-core/src/loops.rs:148`
- `function` `validate_name` - `crates/anvil-core/src/loops.rs:153`
- `function` `load` - `crates/anvil-core/src/loops.rs:160`
- `function` `save` - `crates/anvil-core/src/loops.rs:173`
- `function` `list` - `crates/anvil-core/src/loops.rs:185`
- `function` `trace` - `crates/anvil-core/src/loops.rs:203`
- `function` `agent_report` - `crates/anvil-core/src/loops.rs:218`
- `function` `agent_usage` - `crates/anvil-core/src/loops.rs:237`
<!-- anvil:outline:end -->

# Invariants

- Loop names are plain file names (letters, digits, `-`, `_`), so a name cannot reach outside the loops folder.
- A spec without a goal, an agent or a stop condition does not load.
- A mark counts only at the start of a line, so an agent that prints its prompt back reports nothing.

# Dependencies

`fs_util::atomic_write` for the spec.

# Related

- [commands](../../anvil-cli/commands/overview.md), whose `loops` module runs them.
