---
type: Code Module
title: commands
description: "One module per `anvil` subcommand plus the hook entry points: thin wiring from parsed arguments to the domain crates."
status: draft
generated:
  by: anvil/0.12.3
  at: "2026-12-08T13:55:33.876Z"
sources:
  - id: commands
    resource: "../../../../crates/anvil-cli/src/commands/"
    title: crates/anvil-cli/src/commands/**
    last_modified: "2026-12-08T09:55:28-04:00"
  - id: commands.rs
    resource: "../../../../crates/anvil-cli/src/commands.rs"
    title: crates/anvil-cli/src/commands.rs
    last_modified: "2026-12-08T09:55:28-04:00"
x-anvil-paths:
  - crates/anvil-cli/src/commands/**
  - crates/anvil-cli/src/commands.rs
x-anvil-synced-commit: 2e238fae41dc
---

# Purpose

The binary's behaviour lives in the domain crates; this module turns each parsed command into calls on them and prints the result, keeping business logic out of the CLI.

# Responsibilities

- `commands.rs`: the dispatcher and repository-root resolution shared by every command.
- One file per command (`run`, `check`, `docs`, `mem`, `tasks`, `qa`, `deps`, `db`, `agy`, `mcp`, `update`, `issue`, ...), and `hook/` for the hook events each adapter calls.
- `background`: starts `anvil <args>` detached from a hook (self-update, issue filing).
- Not responsible for domain rules: those live in `anvil-core`, `anvil-graph`, `anvil-docs`, and the other crates.

# Public interface

<!-- anvil:outline:start -->
- `module` `agy` - `crates/anvil-cli/src/commands.rs:3`
- `module` `architecture` - `crates/anvil-cli/src/commands.rs:4`
- `module` `background` - `crates/anvil-cli/src/commands.rs:5`
- `module` `brief` - `crates/anvil-cli/src/commands.rs:6`
- `module` `check` - `crates/anvil-cli/src/commands.rs:7`
- `module` `checkpoint` - `crates/anvil-cli/src/commands.rs:8`
- `module` `circuit` - `crates/anvil-cli/src/commands.rs:9`
- `module` `code` - `crates/anvil-cli/src/commands.rs:10`
- `module` `context` - `crates/anvil-cli/src/commands.rs:11`
- `module` `daemon` - `crates/anvil-cli/src/commands.rs:12`
- `module` `db` - `crates/anvil-cli/src/commands.rs:13`
- `module` `deps` - `crates/anvil-cli/src/commands.rs:14`
- `module` `diff` - `crates/anvil-cli/src/commands.rs:15`
- `module` `docs` - `crates/anvil-cli/src/commands.rs:16`
- `module` `doctor` - `crates/anvil-cli/src/commands.rs:17`
- `module` `graph` - `crates/anvil-cli/src/commands.rs:18`
- `module` `grep` - `crates/anvil-cli/src/commands.rs:19`
- `module` `guard` - `crates/anvil-cli/src/commands.rs:20`
- `module` `hook` - `crates/anvil-cli/src/commands.rs:21`
- `module` `impact` - `crates/anvil-cli/src/commands.rs:22`
- `module` `init` - `crates/anvil-cli/src/commands.rs:23`
- `module` `issue` - `crates/anvil-cli/src/commands.rs:24`
- `module` `mcp` - `crates/anvil-cli/src/commands.rs:25`
- `module` `mem` - `crates/anvil-cli/src/commands.rs:26`
- `module` `orchestrator` - `crates/anvil-cli/src/commands.rs:27`
- `module` `plugin` - `crates/anvil-cli/src/commands.rs:28`
- `module` `prereqs` - `crates/anvil-cli/src/commands.rs:29`
- `module` `prompt` - `crates/anvil-cli/src/commands.rs:30`
- `module` `qa` - `crates/anvil-cli/src/commands.rs:31`
- `module` `ratchet` - `crates/anvil-cli/src/commands.rs:32`
- `module` `readiness` - `crates/anvil-cli/src/commands.rs:33`
- `module` `review` - `crates/anvil-cli/src/commands.rs:34`
- `module` `run` - `crates/anvil-cli/src/commands.rs:35`
- `module` `safe_mode` - `crates/anvil-cli/src/commands.rs:36`
- `module` `search` - `crates/anvil-cli/src/commands.rs:37`
- `module` `sonar` - `crates/anvil-cli/src/commands.rs:38`
- `module` `spec` - `crates/anvil-cli/src/commands.rs:39`
- `module` `stats` - `crates/anvil-cli/src/commands.rs:40`
- `module` `sync` - `crates/anvil-cli/src/commands.rs:41`
- `module` `tasks` - `crates/anvil-cli/src/commands.rs:42`
- `module` `update` - `crates/anvil-cli/src/commands.rs:43`
- `module` `worktree` - `crates/anvil-cli/src/commands.rs:44`
- `class` `ExitCodeError` - `crates/anvil-cli/src/commands.rs:56`
- `method` `silent` - `crates/anvil-cli/src/commands.rs:62`
- `method` `with_message` - `crates/anvil-cli/src/commands.rs:66`
- `function` `dispatch` - `crates/anvil-cli/src/commands.rs:83`
- `function` `resolve_repo_root` - `crates/anvil-cli/src/commands.rs:153`
- `function` `execute` - `crates/anvil-cli/src/commands/agy.rs:20`
- `typealias` `Snapshot` - `crates/anvil-cli/src/commands/agy/changes.rs:13`
- `function` `snapshot` - `crates/anvil-cli/src/commands/agy/changes.rs:16`
- `function` `changed_between` - `crates/anvil-cli/src/commands/agy/changes.rs:33`
- `function` `status` - `crates/anvil-cli/src/commands/agy/hooks.rs:13`
- `class` `AgyModel` - `crates/anvil-cli/src/commands/agy/models.rs:23`
- `class` `AgyFamily` - `crates/anvil-cli/src/commands/agy/models.rs:30`
- `method` `executor_value` - `crates/anvil-cli/src/commands/agy/models.rs:38`
- `function` `available_models` - `crates/anvil-cli/src/commands/agy/models.rs:51`
- `function` `available_families` - `crates/anvil-cli/src/commands/agy/models.rs:56`
- `function` `print` - `crates/anvil-cli/src/commands/agy/models.rs:61`
- `class` `RunArgs` - `crates/anvil-cli/src/commands/agy/run.rs:39`
- `function` `execute` - `crates/anvil-cli/src/commands/agy/run.rs:75`
- ... and 306 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- Commands stay thin: a new behaviour goes into its domain crate, and the command only wires it.
- Slow work a hook asks for (the self-update, filing issue reports) is started detached, so the hook returns at once.
- With the circuit breaker open, reading, searching, plain `git status|diff|log|show|blame`, asking the user, marking the task blocked, saving a memory, and `issue_report` still run; `anvil circuit status` runs and `anvil circuit reset` asks the user, also after a `cd`/`Set-Location` and with discarded streams (`2>&1`); everything else is denied with that list.
- A failed shell call is fingerprinted by its text (`stderr`, `output`, `stdout`, or the `error` of a Claude Code `PostToolUseFailure`), so only repeated identical failures open the breaker.
- Linked memories are recalled once per session and agent, for files opened with Read or an edit tool, read through a shell reader (`cat`, `head`, `sed -n`, after any leading `cd`), or returned by `graph_read_symbol`, `graph_outline`, and `context_pack`.
- A turn begins with `UserPromptSubmit`, or with an Antigravity `PreInvocation` whose user text differs from the last one; only then do the search cascade and the docs reminders reset.
- The backend database `Stop` gate ignores files whose change only touches comments and blank lines; after a successful machine-wide install, `PostToolUse` reminds the agent to save it in global memory.
- With brief replies on (`anvil brief`, a setting of the user), `SessionStart` gives the session the rules, each user prompt after that carries a one-line reminder, and switching them off sends one notice; both adapters get them.
- `tasks verify --record` closes a task only when the review gate allows it (else it records the pass in progress) and saves the work record when it closes; `tasks update --verify` sets the command it runs.

# Dependencies

Every domain crate (`anvil-core`, `anvil-graph`, `anvil-docs`, `anvil-memory`, `anvil-tasks`, `anvil-hooks`, `anvil-adapters`, `anvil-mcp`, `anvil-qa`, `anvil-deps`, `anvil-ast`), plus [cli](../cli/overview.md), [daemon](../daemon/overview.md), and [ui](../ui/overview.md).

# Related

- [cli](../cli/overview.md)
- [daemon](../daemon/overview.md)
- [ui](../ui/overview.md)
