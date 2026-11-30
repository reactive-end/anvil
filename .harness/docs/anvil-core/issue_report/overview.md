---
type: Code Module
title: issue_report
description: "Auto-issue: defects of Anvil that agents report are sanitized, queued per user, and filed on GitHub with the signed-in gh account when the turn ends."
status: draft
generated:
  by: anvil/0.10.0
  at: "2026-11-30T22:25:15.740Z"
x-anvil-paths:
  - crates/anvil-core/src/issue_report.rs
  - crates/anvil-core/src/issue_report/**
  - crates/anvil-core/src/config/issues.rs
  - crates/anvil-cli/src/commands/issue.rs
  - crates/anvil-cli/src/commands/issue/**
  - crates/anvil-mcp/src/tools_issue.rs
x-anvil-synced-commit: 781e82fb9346
x-anvil-synced-digest: 6c1cd2b2e2e5209c
---
# issue_report

## Purpose

Agents hit Anvil's own defects (a Vite app's root files flagged by root hygiene, a guard blocking a legitimate step) and could only tell the user, who had to file them by hand. Agents now report them with `issue_report` / `anvil issue report`; Anvil files them on its repository at the end of the turn, as the user's `gh` account, so the maintainer can judge whether each one is real and reproducible.

## Responsibilities

- `anvil_core::issue_report`: `IssueDraft` to `QueuedIssue` (sanitize, validate, fingerprint), `IssueStore` (`~/.anvil/issues/pending|sent/<id>.json`), `report` (honours `issues.mode`), the issue title, body and repeat comment.
- `anvil_core::issue_report::sanitize`: removes secrets (the memory redactor, passed in), the repository and home paths, other absolute paths (keeps the file name), the project and parent folder names (unless generic), e-mail addresses; caps every field.
- `anvil_core::config::issues`: `IssuesConfig` (`mode` auto|confirm|off, `max_per_day` 5, `repo` reactive-end/anvil) in `~/.anvil/config.json`.
- `anvil-cli` `commands/issue`: `anvil issue report|list|send|mode`, `after_turn()` for the `Stop` hook (starts `anvil issue send --background` detached in `auto` mode), `session_notice()` for `SessionStart`; `issue/gh.rs` files through the GitHub CLI.
- `anvil-mcp` `tools_issue`: the `issue_report` tool.
- Not responsible for deciding what is a defect: the agent does, following the managed instructions.

## Public interface

<!-- anvil:outline:start -->
- `function` `execute` - `crates/anvil-cli/src/commands/issue.rs:21`
- `function` `project_stacks` - `crates/anvil-cli/src/commands/issue.rs:49`
- `function` `after_turn` - `crates/anvil-cli/src/commands/issue.rs:134`
- `function` `session_notice` - `crates/anvil-cli/src/commands/issue.rs:149`
- `class` `Filed` - `crates/anvil-cli/src/commands/issue/gh.rs:15`
- `method` `url` - `crates/anvil-cli/src/commands/issue/gh.rs:21`
- `function` `file` - `crates/anvil-cli/src/commands/issue/gh.rs:29`
- `module` `sanitize` - `crates/anvil-core/src/issue_report.rs:7`
- `class` `IssueKind` - `crates/anvil-core/src/issue_report.rs:24`
- `method` `as_str` - `crates/anvil-core/src/issue_report.rs:38`
- `method` `label` - `crates/anvil-core/src/issue_report.rs:49`
- `class` `IssueDraft` - `crates/anvil-core/src/issue_report.rs:79`
- `class` `QueuedIssue` - `crates/anvil-core/src/issue_report.rs:93`
- `class` `QueueOutcome` - `crates/anvil-core/src/issue_report.rs:122`
- `class` `IssueStore` - `crates/anvil-core/src/issue_report.rs:133`
- `method` `user` - `crates/anvil-core/src/issue_report.rs:139`
- `method` `at` - `crates/anvil-core/src/issue_report.rs:144`
- `method` `queue` - `crates/anvil-core/src/issue_report.rs:150`
- `method` `pending` - `crates/anvil-core/src/issue_report.rs:173`
- `method` `sent` - `crates/anvil-core/src/issue_report.rs:180`
- `method` `mark_sent` - `crates/anvil-core/src/issue_report.rs:187`
- `method` `mark_failed` - `crates/anvil-core/src/issue_report.rs:199`
- `method` `filed_last_day` - `crates/anvil-core/src/issue_report.rs:206`
- `method` `take_unannounced` - `crates/anvil-core/src/issue_report.rs:217`
- `method` `dir` - `crates/anvil-core/src/issue_report.rs:229`
- `function` `fingerprint` - `crates/anvil-core/src/issue_report.rs:302`
- `function` `issue_title` - `crates/anvil-core/src/issue_report/render.rs:6`
- `function` `render_body` - `crates/anvil-core/src/issue_report/render.rs:11`
- `function` `render_repeat_comment` - `crates/anvil-core/src/issue_report/render.rs:46`
- `constant` `MAX_FIELD_CHARS` - `crates/anvil-core/src/issue_report/sanitize.rs:10`
- `constant` `MAX_TITLE_CHARS` - `crates/anvil-core/src/issue_report/sanitize.rs:12`
- `class` `Sanitizer` - `crates/anvil-core/src/issue_report/sanitize.rs:16`
- `method` `for_repo` - `crates/anvil-core/src/issue_report/sanitize.rs:33`
- `method` `clean` - `crates/anvil-core/src/issue_report/sanitize.rs:67`
<!-- anvil:outline:end -->

## Invariants

- Nothing unsanitized is stored or sent: drafts are cleaned before they reach disk.
- One defect, one issue: the report id (12 hex of kind, component, title words) is written in the body; `send` searches it (`gh issue list --search`) and comments on a match instead of filing again; a report already filed for this Anvil version is not queued again.
- At most `max_per_day` filings in 24 hours; one sender at a time (`issues/send.lock`); a failure keeps the report pending with `last_error`, shown at the next session.
- Filing never runs in CI or with `ANVIL_NO_ISSUES`, and never blocks a hook: the `Stop` hook only starts a detached process.

## Dependencies

The GitHub CLI (`gh`, or `ANVIL_GH`) signed in with rights to open issues on the repository; `user_config::anvil_dir` for the store; `chrono` and `sha2`.

## Related

- [self_update](../self_update/overview.md)
- [config](../config/overview.md)
