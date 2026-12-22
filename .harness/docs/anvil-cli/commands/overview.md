---
type: Code Module
title: commands
description: "One module per `anvil` subcommand plus the hook entry points: thin wiring from parsed arguments to the domain crates."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:09.267Z"
sources:
  - id: commands
    resource: "../../../../crates/anvil-cli/src/commands/"
    title: crates/anvil-cli/src/commands/**
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: commands.rs
    resource: "../../../../crates/anvil-cli/src/commands.rs"
    title: crates/anvil-cli/src/commands.rs
    last_modified: "2026-12-21T19:22:56-04:00"
x-anvil-paths:
  - crates/anvil-cli/src/commands/**
  - crates/anvil-cli/src/commands.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 95ecf381bb88d06f
---

# Purpose

The binary's behaviour lives in the domain crates; this module turns each parsed command into calls on them and prints the result, keeping business logic out of the CLI.

# Responsibilities

- `commands.rs`: the dispatcher and repository-root resolution shared by every command.
- One file per command (`run`, `check`, `docs`, `mem`, `tasks`, `qa`, `deps`, `db`, `agy`, `mcp`, `update`, `issue`, ...), and `hook/` for the hook events each adapter calls.
- `background`: starts `anvil <args>` detached from a hook (self-update, issue filing).
- Not responsible for domain rules: those live in `anvil-core`, `anvil-graph`, `anvil-docs`, and the other crates.
- `hook/interrupt`: `Interrupt` records who stopped the turn and leaves the next prompt of the session a notice naming the changed files `Stop` never checked (a rewind owes nothing); `PreSkillShellCommand` runs the security guard on a skill's inline shell command and refuses what it would deny or ask.
- `hook/output`: on `PostToolUse`, Bash and PowerShell output past `hooks.compress_output_lines` reaches the model shortened, with the full text in `.harness/.state/logs/` (commands already run through `anvil run` are left alone).
- `orchestrator`: `setup` and `on` wire the adapters the pair needs and the repository lacks (Claude Code always, Antigravity for an `agy:` executor; adapters become `all`), then refresh the local-files block so the generated agents stay out of git; `setup` without flags and without a terminal keeps the configured models and says so.
- `check/verdict`: `anvil check` passes, fails, or answers NOT VERIFIED (exit 1) when a typechecker or
  test runner the project declares could not run; `--allow-unverified` accepts the change without it.
  A pass no typechecker or test covers says so, and a file that fails to be analysed is an error of
  that file, not the end of the check.
- `check --base <ref>` judges what the branch changed since it left `<ref>`, for CI; `check/judges` then
  names the changed files that judge the change itself (Anvil's config and rules, CI, linters).
- `check/failures`: runs the failed test files again one by one. One that passes on the same code is
  unstable; it is excused only when the history shows it was so on earlier code. `--against-base` runs
  them on the code before the change too, which informs and never clears a failure.
- `check/commit_msg` and `hook/git_install`: the `commit-msg` git hook and the installer of both git hooks; see [commit_intent](../../anvil-core/commit_intent/overview.md).
- `hook/tools`: `PreToolUse` runs the security guard, then the isolation guard (`anvil_hooks::isolation`), the search guard and the token guards, and refuses a `git commit` whose message hides the files it removes (`anvil_hooks::commit_intent`); a call they all let through that is a read-only database query (`anvil_hooks::db_reads`) is approved for Claude Code unless `security_guard.prompt_database_reads` is set.
- `hook/session`: `SessionStart` first writes the local skills a clone lacks (`anvil_adapters::sync::restore_local_skills`), then reports drift. Every `SessionStart` puts the repository's pins back in front of the agent; after a compaction it also restates safe mode, orchestrator mode and the working rules.
- `doctor`: also warns when Claude Code is in use on the machine (`anvil_adapters::host`) but the repository's adapters leave it out, with the `anvil sync --adapter all` fix; `init` and `sync` print the adapter auto-detection chose and why, and the same warning.
- `hook/search_guard`: the graph -> docs -> code order per subject: a code search for words the agent (main thread or subagent) has not looked up this turn is answered once with the cascade's graph and docs hits; searches of files it names, sweeps for several exact names and sentence-like text pass, and a shell command that does more than search (builds, edits, runs a script) is never refused: it runs and gets the hits as an advisory.
- `tasks done` and `tasks record` print the docs steps `anvil_docs::followup` finds for the task's files (`Docs:` lines), as the MCP `task_done` and `task_record` return them.
- `hook/stop` and `hook/stop_holds`: `Stop` judges the turn's files (circuit breaker, sub-repositories,
  Tier 0, rules, tests, backend database). A finding holds the turn and the next `Stop` judges it again,
  three holds a turn at most (`MAX_HOLDS`); then the turn ends and the person is told what is left.
- `hook/docs_gate`: the `Stop` gate for undocumented work. Each session has a window (`.harness/.state/sessions/<session>.docs.json`): when its unsettled work began, whether it ran `git commit` since, what it was already asked to document, and the line fingerprints of the files it documented. `Stop` judges the session's files written during the window, dirty or in the user's own commits of it (a turn that only commits earlier work asks for nothing), and holds for what `followup::for_turn` finds and was not asked yet. Each question is recorded before it is asked: no record, no hold, so it cannot loop. An open or just blocked task keeps the window open; a `Stop` that passes closes it.
- `doctor/security`: `anvil doctor --security`, the ten agent security mechanisms from Claude Code's settings and Anvil's, then the guard's attack probes; a probe the guard misses exits 1, and those that run only because safe mode is off are counted and named.
- `eval`: `anvil eval run`, built-in hook cases in both directions on a fresh scratch repository (`eval/builtin`), the gates that must not give a false green (`eval/gates`), the project's `.harness/evals/*.json` cases, and the injected-context footprint against `.harness/evals/baseline.json`.
- `loops`: `anvil loop init|run|stop|status|list`, an agent run again and again toward a goal until `done_when` (and the verifier) pass, halting on budgets, repeated identical failures, iterations that change nothing, a failing agent or the kill switch, with a trace and report under `.harness/.state/loops/<name>/`.
- `pin`: `anvil pin add|list|remove`; `ratchet`: also `audit`, `renew` and `retire`; `mem forget --reason` leaves a tombstone.
- `mem review`: prints what `anvil_memory::review` finds; `canary plant|status|remove`: the planted
  honeytoken (see [canary](../../anvil-core/canary/overview.md)).

# Public interface

<!-- anvil:outline:start -->
- `module` `agy` - `crates/anvil-cli/src/commands.rs:3`
- `module` `architecture` - `crates/anvil-cli/src/commands.rs:4`
- `module` `background` - `crates/anvil-cli/src/commands.rs:5`
- `module` `brief` - `crates/anvil-cli/src/commands.rs:6`
- `module` `canary` - `crates/anvil-cli/src/commands.rs:7`
- `module` `check` - `crates/anvil-cli/src/commands.rs:8`
- `module` `checkpoint` - `crates/anvil-cli/src/commands.rs:9`
- `module` `circuit` - `crates/anvil-cli/src/commands.rs:10`
- `module` `code` - `crates/anvil-cli/src/commands.rs:11`
- `module` `context` - `crates/anvil-cli/src/commands.rs:12`
- `module` `daemon` - `crates/anvil-cli/src/commands.rs:13`
- `module` `db` - `crates/anvil-cli/src/commands.rs:14`
- `module` `deps` - `crates/anvil-cli/src/commands.rs:15`
- `module` `diff` - `crates/anvil-cli/src/commands.rs:16`
- `module` `docs` - `crates/anvil-cli/src/commands.rs:17`
- `module` `doctor` - `crates/anvil-cli/src/commands.rs:18`
- `module` `eval` - `crates/anvil-cli/src/commands.rs:19`
- `module` `graph` - `crates/anvil-cli/src/commands.rs:20`
- `module` `grep` - `crates/anvil-cli/src/commands.rs:21`
- `module` `guard` - `crates/anvil-cli/src/commands.rs:22`
- `module` `hook` - `crates/anvil-cli/src/commands.rs:23`
- `module` `impact` - `crates/anvil-cli/src/commands.rs:24`
- `module` `init` - `crates/anvil-cli/src/commands.rs:25`
- `module` `issue` - `crates/anvil-cli/src/commands.rs:26`
- `module` `loops` - `crates/anvil-cli/src/commands.rs:27`
- `module` `mcp` - `crates/anvil-cli/src/commands.rs:28`
- `module` `mem` - `crates/anvil-cli/src/commands.rs:29`
- `module` `orchestrator` - `crates/anvil-cli/src/commands.rs:30`
- `module` `pin` - `crates/anvil-cli/src/commands.rs:31`
- `module` `plugin` - `crates/anvil-cli/src/commands.rs:32`
- `module` `prereqs` - `crates/anvil-cli/src/commands.rs:33`
- `module` `prompt` - `crates/anvil-cli/src/commands.rs:34`
- `module` `qa` - `crates/anvil-cli/src/commands.rs:35`
- `module` `ratchet` - `crates/anvil-cli/src/commands.rs:36`
- `module` `readiness` - `crates/anvil-cli/src/commands.rs:37`
- `module` `review` - `crates/anvil-cli/src/commands.rs:38`
- `module` `run` - `crates/anvil-cli/src/commands.rs:39`
- `module` `safe_mode` - `crates/anvil-cli/src/commands.rs:40`
- `module` `search` - `crates/anvil-cli/src/commands.rs:41`
- `module` `sonar` - `crates/anvil-cli/src/commands.rs:42`
- `module` `spec` - `crates/anvil-cli/src/commands.rs:43`
- `module` `stats` - `crates/anvil-cli/src/commands.rs:44`
- `module` `sync` - `crates/anvil-cli/src/commands.rs:45`
- `module` `tasks` - `crates/anvil-cli/src/commands.rs:46`
- `module` `update` - `crates/anvil-cli/src/commands.rs:47`
- `module` `worktree` - `crates/anvil-cli/src/commands.rs:48`
- `class` `ExitCodeError` - `crates/anvil-cli/src/commands.rs:60`
- `method` `silent` - `crates/anvil-cli/src/commands.rs:66`
- `method` `with_message` - `crates/anvil-cli/src/commands.rs:70`
- `function` `dispatch` - `crates/anvil-cli/src/commands.rs:87`
- `function` `resolve_repo_root` - `crates/anvil-cli/src/commands.rs:188`
- `function` `print_switch` - `crates/anvil-cli/src/commands.rs:205`
- `function` `execute` - `crates/anvil-cli/src/commands/agy.rs:20`
- `typealias` `Snapshot` - `crates/anvil-cli/src/commands/agy/changes.rs:13`
- `function` `snapshot` - `crates/anvil-cli/src/commands/agy/changes.rs:16`
- `function` `changed_between` - `crates/anvil-cli/src/commands/agy/changes.rs:33`
- `function` `status` - `crates/anvil-cli/src/commands/agy/hooks.rs:13`
- `class` `AgyModel` - `crates/anvil-cli/src/commands/agy/models.rs:23`
- `class` `AgyFamily` - `crates/anvil-cli/src/commands/agy/models.rs:30`
- `method` `executor_value` - `crates/anvil-cli/src/commands/agy/models.rs:38`
- ... and 362 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- Commands stay thin: a new behaviour goes into its domain crate, and the command only wires it.
- Slow work a hook asks for (the self-update, filing issue reports) is started detached, so the hook returns at once.
- A gate that could not look never reads as clean: when `git`, a rule file or the configuration cannot
  be read, `Stop` says so, and hooks go on with the last configuration that worked.
- With the circuit breaker open, reading, searching, plain `git status|diff|log|show|blame`, asking the user, marking the task blocked, saving a memory, and `issue_report` still run; `anvil circuit status` runs and `anvil circuit reset` asks the user, also after a `cd`/`Set-Location` and with discarded streams (`2>&1`); everything else is denied with that list.
- A failed shell call is fingerprinted by its text (`stderr`, `output`, `stdout`, or the `error` of a Claude Code `PostToolUseFailure`), so only repeated identical failures open the breaker.
- Linked memories are recalled once per session and agent, for files opened with Read or an edit tool, read through a shell reader (`cat`, `head`, `sed -n`, after any leading `cd`), or returned by `graph_read_symbol`, `graph_outline`, and `context_pack`.
- A turn begins with `UserPromptSubmit`, or with an Antigravity `PreInvocation` whose user text differs from the last one; only then do the search cascade and the docs reminders reset.
- The backend database `Stop` gate ignores files whose change only touches comments and blank lines; after a successful machine-wide install, `PostToolUse` reminds the agent to save it in global memory.
- With brief replies on (`anvil brief`, a setting of the user), `SessionStart` gives the session the rules, each user prompt after that carries a one-line reminder, and switching them off sends one notice; both adapters get them.
- `tasks verify --record` closes a task only when the review gate allows it (else it records the pass in progress) and saves the work record when it closes; `tasks start --verify` and `tasks update --verify` set the command it runs, and starting without one or closing unchecked prints a `verify-hint`.
- A loop never commits or pushes, and exits 2 whenever it halts short of its goal so a scheduler notices.
- `anvil eval` measures the footprint on a scratch repository with its own global home, so the numbers describe the release, not the project or the person's settings.

# Dependencies

Every domain crate (`anvil-core`, `anvil-graph`, `anvil-docs`, `anvil-memory`, `anvil-tasks`, `anvil-hooks`, `anvil-adapters`, `anvil-mcp`, `anvil-qa`, `anvil-deps`, `anvil-ast`), plus [cli](../cli/overview.md), [daemon](../daemon/overview.md), and [ui](../ui/overview.md).

# Related

- [cli](../cli/overview.md)
- [daemon](../daemon/overview.md)
- [ui](../ui/overview.md)
