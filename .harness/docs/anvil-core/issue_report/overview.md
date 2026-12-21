---
type: Code Module
title: issue_report
description: "Auto-issue: defects of Anvil that agents report are sanitized, queued per user, and filed on GitHub with the signed-in gh account when the user sends them."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:42.293Z"
sources:
  - id: issue_report.rs
    resource: "../../../../crates/anvil-core/src/issue_report.rs"
    title: crates/anvil-core/src/issue_report.rs
    last_modified: "2026-11-30T18:31:13-04:00"
  - id: issue_report
    resource: "../../../../crates/anvil-core/src/issue_report/"
    title: crates/anvil-core/src/issue_report/**
    last_modified: "2026-11-30T19:14:12-04:00"
  - id: issues.rs
    resource: "../../../../crates/anvil-core/src/config/issues.rs"
    title: crates/anvil-core/src/config/issues.rs
    last_modified: "2026-11-30T18:31:13-04:00"
  - id: issue.rs
    resource: "../../../../crates/anvil-cli/src/commands/issue.rs"
    title: crates/anvil-cli/src/commands/issue.rs
    last_modified: "2026-11-30T18:31:13-04:00"
  - id: issue
    resource: "../../../../crates/anvil-cli/src/commands/issue/"
    title: crates/anvil-cli/src/commands/issue/**
    last_modified: "2026-11-30T18:31:13-04:00"
  - id: tools_issue.rs
    resource: "../../../../crates/anvil-mcp/src/tools_issue.rs"
    title: crates/anvil-mcp/src/tools_issue.rs
    last_modified: "2026-11-30T18:31:13-04:00"
x-anvil-paths:
  - crates/anvil-core/src/issue_report.rs
  - crates/anvil-core/src/issue_report/**
  - crates/anvil-core/src/config/issues.rs
  - crates/anvil-cli/src/commands/issue.rs
  - crates/anvil-cli/src/commands/issue/**
  - crates/anvil-mcp/src/tools_issue.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 4f27fcd5a4d58a1c
---

# Purpose

Agents hit Anvil's own defects (a Vite app's root files flagged by root hygiene, a guard blocking a legitimate step) and could only tell the user, who had to file them by hand. Agents now report them with `issue_report` / `anvil issue report`; they wait in the user's queue until the user files them on Anvil's repository with `anvil issue send`, as their `gh` account (or, with `anvil issue mode auto`, at the end of the turn), so the maintainer can judge whether each one is real and reproducible.

# Responsibilities

- `anvil_core::issue_report`: `IssueDraft` to `QueuedIssue` (sanitize, validate, fingerprint), `IssueStore` (`~/.anvil/issues/pending|sent/<id>.json`), `report` (honours `issues.mode`), the issue title, body and repeat comment.
- `anvil_core::issue_report::sanitize`: removes secrets (the memory redactor, passed in), the repository and home paths (as given, resolved, and without macOS's `/private` prefix), other absolute paths (keeps the file name), the project and parent folder names (unless generic), e-mail addresses; caps every field.
- `anvil_core::config::issues`: `IssuesConfig` (`mode` confirm (default: the repository is public) | auto | off, `max_per_day` 5, `repo` reactive-end/anvil) in `~/.anvil/config.json`.
- `anvil-cli` `commands/issue`: `anvil issue report|list|send|mode`, `after_turn()` for the `Stop` hook (starts `anvil issue send --background` detached in `auto` mode), `session_notice()` for `SessionStart`; `issue/gh.rs` files through the GitHub CLI.
- `anvil-mcp` `tools_issue`: the `issue_report` tool.
- Not responsible for deciding what is a defect: the agent does, following the managed instructions.

# Public interface

<!-- anvil:outline:start -->
- `function` `execute` - `crates/anvil-cli/src/commands/issue.rs:21`
- `function` `project_stacks` - `crates/anvil-cli/src/commands/issue.rs:57`
- `function` `after_turn` - `crates/anvil-cli/src/commands/issue.rs:149`
- `function` `session_notice` - `crates/anvil-cli/src/commands/issue.rs:165`
- `class` `Filed` - `crates/anvil-cli/src/commands/issue/gh.rs:15`
- `method` `url` - `crates/anvil-cli/src/commands/issue/gh.rs:21`
- `function` `file` - `crates/anvil-cli/src/commands/issue/gh.rs:29`
- `class` `IssueMode` - `crates/anvil-core/src/config/issues.rs:8`
- `method` `as_str` - `crates/anvil-core/src/config/issues.rs:19`
- `constant` `DEFAULT_ISSUE_REPO` - `crates/anvil-core/src/config/issues.rs:42`
- `constant` `DEFAULT_MAX_PER_DAY` - `crates/anvil-core/src/config/issues.rs:44`
- `class` `IssuesConfig` - `crates/anvil-core/src/config/issues.rs:48`
- `method` `is_default` - `crates/anvil-core/src/config/issues.rs:66`
- `method` `repo` - `crates/anvil-core/src/config/issues.rs:71`
- `module` `sanitize` - `crates/anvil-core/src/issue_report.rs:7`
- `class` `IssueKind` - `crates/anvil-core/src/issue_report.rs:25`
- `method` `as_str` - `crates/anvil-core/src/issue_report.rs:39`
- `method` `label` - `crates/anvil-core/src/issue_report.rs:50`
- `class` `IssueDraft` - `crates/anvil-core/src/issue_report.rs:80`
- `class` `QueuedIssue` - `crates/anvil-core/src/issue_report.rs:94`
- `class` `QueueOutcome` - `crates/anvil-core/src/issue_report.rs:123`
- `class` `IssueStore` - `crates/anvil-core/src/issue_report.rs:134`
- `method` `user` - `crates/anvil-core/src/issue_report.rs:140`
- `method` `at` - `crates/anvil-core/src/issue_report.rs:145`
- `method` `queue` - `crates/anvil-core/src/issue_report.rs:151`
- `method` `pending` - `crates/anvil-core/src/issue_report.rs:174`
- `method` `sent` - `crates/anvil-core/src/issue_report.rs:181`
- `method` `mark_sent` - `crates/anvil-core/src/issue_report.rs:188`
- `method` `mark_failed` - `crates/anvil-core/src/issue_report.rs:200`
- `method` `filed_last_day` - `crates/anvil-core/src/issue_report.rs:207`
- `method` `take_unannounced` - `crates/anvil-core/src/issue_report.rs:218`
- `method` `dir` - `crates/anvil-core/src/issue_report.rs:230`
- `function` `report` - `crates/anvil-core/src/issue_report.rs:261`
- `function` `outcome_message` - `crates/anvil-core/src/issue_report.rs:276`
- `function` `fingerprint` - `crates/anvil-core/src/issue_report.rs:342`
- `function` `issue_title` - `crates/anvil-core/src/issue_report/render.rs:6`
- `function` `render_body` - `crates/anvil-core/src/issue_report/render.rs:11`
- `function` `render_repeat_comment` - `crates/anvil-core/src/issue_report/render.rs:49`
- `constant` `MAX_FIELD_CHARS` - `crates/anvil-core/src/issue_report/sanitize.rs:10`
- `constant` `MAX_TITLE_CHARS` - `crates/anvil-core/src/issue_report/sanitize.rs:12`
- `class` `Sanitizer` - `crates/anvil-core/src/issue_report/sanitize.rs:16`
- `method` `for_repo` - `crates/anvil-core/src/issue_report/sanitize.rs:51`
- `method` `clean` - `crates/anvil-core/src/issue_report/sanitize.rs:88`
- `function` `handle_issue_report` - `crates/anvil-mcp/src/tools_issue.rs:12`
<!-- anvil:outline:end -->

# Invariants

- Nothing unsanitized is stored or sent: drafts are cleaned before they reach disk.
- One defect, one issue: the report id (12 hex of kind, component, title words) is written in the body; `send` searches it (`gh issue list --search`) and comments on a match instead of filing again; a report already filed for this Anvil version is not queued again.
- At most `max_per_day` filings in 24 hours; one sender at a time (`issues/send.lock`); a failure keeps the report pending with `last_error`, shown at the next session.
- Filing never runs in CI or with `ANVIL_NO_ISSUES`, and never blocks a hook: the `Stop` hook only starts a detached process.

# Dependencies

The GitHub CLI (`gh`, or `ANVIL_GH`) signed in with rights to open issues on the repository; `user_config::anvil_dir` for the store; `chrono` and `sha2`.

# Related

- [self_update](../self_update/overview.md)
- [config](../config/overview.md)
