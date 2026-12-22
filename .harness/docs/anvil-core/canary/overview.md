---
type: Code Module
title: canary
description: "The planted honeytoken: a made-up secret whose appearance in an agent's call or result shows that something went looking for credentials."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:19.557Z"
sources:
  - id: canary.rs
    resource: "../../../../crates/anvil-core/src/canary.rs"
    title: crates/anvil-core/src/canary.rs
  - id: canary.rs-2
    resource: "../../../../crates/anvil-hooks/src/canary.rs"
    title: crates/anvil-hooks/src/canary.rs
x-anvil-paths:
  - crates/anvil-core/src/canary.rs
  - crates/anvil-hooks/src/canary.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 2e3e5bb44939841b
---

# Purpose

Guards judge the commands they know; text hidden in a page or a file can still lead an agent to credentials by a way nobody listed. A secret that no task needs turns that into something that can be seen: when it shows up, something went looking.

# Responsibilities

- `anvil-core`'s `canary`: plants the decoy, keeps it out of Git through the clone's own exclude file, records its token, recognises the token in a text, and keeps the list of alerts.
- `anvil-hooks`' `canary`: `check_call` refuses a tool call that carries the token (before every other guard, with safe mode on or off) and `check_result` warns about a result that shows it.
- Not responsible for filtering text: a page or file with an injected order still reaches the agent.

# Public interface

<!-- anvil:outline:start -->
- `constant` `STATE_FILE` - `crates/anvil-core/src/canary.rs:15`
- `constant` `DEFAULT_FILE` - `crates/anvil-core/src/canary.rs:18`
- `class` `Canary` - `crates/anvil-core/src/canary.rs:22`
- `class` `Alert` - `crates/anvil-core/src/canary.rs:31`
- `method` `load` - `crates/anvil-core/src/canary.rs:39`
- `method` `is_in` - `crates/anvil-core/src/canary.rs:46`
- `function` `plant` - `crates/anvil-core/src/canary.rs:73`
- `function` `remove` - `crates/anvil-core/src/canary.rs:120`
- `function` `record_alert` - `crates/anvil-core/src/canary.rs:130`
- `function` `alerts` - `crates/anvil-core/src/canary.rs:139`
- `function` `check_call` - `crates/anvil-hooks/src/canary.rs:13`
- `function` `check_result` - `crates/anvil-hooks/src/canary.rs:27`
<!-- anvil:outline:end -->

# Invariants

- One canary per repository; planting never overwrites a file, and refuses a name that Git would offer to commit.
- The token is recognised as it is, reversed, in hexadecimal, and in Base64 at any alignment.
- A refusal or a warning names the decoy file and never repeats the token.
- Only the user takes it away: `anvil canary remove` and writes to its state file are among the guard's own protections.

# Dependencies

`git` for the exclude file, and the hook contract of `anvil-adapters` for the answers.

# Related

- [security_guard](../../anvil-hooks/security_guard/overview.md), which protects its state and refuses its removal.
- [commands](../../anvil-cli/commands/overview.md): `anvil canary` and the hooks that call it.
