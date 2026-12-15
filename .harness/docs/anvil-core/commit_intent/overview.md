---
type: Code Module
title: commit_intent
description: "Compares the files a commit removes with what its message says, in the `commit-msg` git hook and before an agent's `git commit`."
status: draft
generated:
  by: anvil/0.14.1
  at: "2026-12-15T03:31:49.915Z"
sources:
  - id: commit_intent.rs
    resource: "../../../../crates/anvil-core/src/commit_intent.rs"
    title: crates/anvil-core/src/commit_intent.rs
  - id: commit_intent
    resource: "../../../../crates/anvil-core/src/commit_intent/"
    title: crates/anvil-core/src/commit_intent/**
  - id: commit_intent.rs-2
    resource: "../../../../crates/anvil-core/src/config/commit_intent.rs"
    title: crates/anvil-core/src/config/commit_intent.rs
  - id: commit_intent.rs-3
    resource: "../../../../crates/anvil-hooks/src/commit_intent.rs"
    title: crates/anvil-hooks/src/commit_intent.rs
  - id: commit_msg.rs
    resource: "../../../../crates/anvil-cli/src/commands/check/commit_msg.rs"
    title: crates/anvil-cli/src/commands/check/commit_msg.rs
  - id: git_install.rs
    resource: "../../../../crates/anvil-cli/src/commands/hook/git_install.rs"
    title: crates/anvil-cli/src/commands/hook/git_install.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-core/src/commit_intent.rs
  - crates/anvil-core/src/commit_intent/**
  - crates/anvil-core/src/config/commit_intent.rs
  - crates/anvil-hooks/src/commit_intent.rs
  - crates/anvil-cli/src/commands/check/commit_msg.rs
  - crates/anvil-cli/src/commands/hook/git_install.rs
x-anvil-synced-commit: 0527e2e6a3fa
x-anvil-synced-digest: 0d1ea8fd9aa00410
---

# Purpose

Tests and linters judge the code a commit adds, so files it quietly drops go unnoticed. Commit `e9625a0` said `test(isolation)` and removed 655 files an earlier `git rm --cached` had left in the index; the pre-commit check passed, since it never sees the message. This module makes a commit that removes many files, or stops tracking files still on disk, state how many.

# Responsibilities

- `anvil_core::commit_intent`: `pending_removal` lists what a commit made now would remove (the staged deletions, plus what the given `Staging` would add), and `unexplained` says why a message does not account for it.
- `anvil_hooks::commit_intent`: finds the first `git commit` of an agent's shell command (through `cd`, `git -C`, nested shells, and heredoc messages) and refuses it before it runs.
- `check/commit_msg`: `anvil check --commit-msg <file>`, what the `commit-msg` git hook runs. Silent when the commit is fine.
- `hook/git_install`: installs the `pre-commit` and `commit-msg` snippets next to what the user wrote. `refresh_git_hooks` (run by `anvil sync`) adds missing ones only where `pre-commit` is already Anvil's, since git hooks are opt-in.
- Not responsible for the kind of change: a `docs:` commit that touches code passes, because the diff classifier cannot tell comments from logic.

# Public interface

<!-- anvil:outline:start -->
- `function` `install_pre_commit_hook` - `crates/anvil-cli/src/commands/hook/git_install.rs:15`
<!-- anvil:outline:end -->

# Invariants

- The way out is the number itself, standing alone in the message: it works in any language and is checked exactly. `#655`, `v0.655`, and `1655` do not count.
- A deleted file whose name (without folder, extension, or case) is also added is a move, not a removal. Git's own rename detection runs first.
- Merges, squash merges, reverts, cherry-picks, and rebases pass: their deletions were accounted for where they were first committed.
- Only one judge per repository: `PreToolUse` stays out where the `commit-msg` hook is installed. Both could count differently, and then no number would satisfy both.
- `PreToolUse` reads the index before the command runs, so it passes commands that rewrite the index first (`reset`, `restore`, `rm`, ...) or commit only named paths, and any git error. The git hook fails closed instead: exit status 1 stops the commit.
- The git hook ignores any other exit status, so an `anvil` too old to know `--commit-msg` (status 2) does not lock the repository.

# Dependencies

`git` for the index and rename detection, the shell expander of `anvil-hooks` to find the commit inside a command line, and the `commit_intent` section of the configuration.

# Related

- [git](../git/overview.md)
- [config](../config/overview.md)
- [shell](../../anvil-hooks/shell/overview.md)
- [commands](../../anvil-cli/commands/overview.md)
