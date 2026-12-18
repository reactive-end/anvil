---
type: Code Module
title: isolation
description: "PreToolUse isolation guard: a tool call whose path leaves the repository asks the user, or is refused with safe mode off."
status: draft
generated:
  by: anvil/0.14.4
  at: "2026-12-18T13:51:10.372Z"
sources:
  - id: isolation.rs
    resource: "../../../../crates/anvil-hooks/src/isolation.rs"
    title: crates/anvil-hooks/src/isolation.rs
    last_modified: "2026-12-15T00:41:29-04:00"
  - id: isolation
    resource: "../../../../crates/anvil-hooks/src/isolation/"
    title: crates/anvil-hooks/src/isolation/**
    last_modified: "2026-12-15T00:41:29-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/isolation.rs
  - crates/anvil-hooks/src/isolation/**
x-anvil-synced-commit: 81797b0768fb
x-anvil-synced-digest: 427acb22e2fef6ad
---

# Purpose

Asked to build a login, an agent may go looking in a sibling project for one to copy. This guard stops a session at its repository's edge: file tools, path-taking shell commands, and filesystem MCP tools that reach another project need the user.

# Responsibilities

- Paths of Claude Code and Antigravity file tools (`Read`, `Edit`, `Grep`, `Glob`, `view_file`, `grep_search`, ...), of filesystem MCP servers, and the operands of shell programs that read, list, search, copy, change into, or run a path (`cat`, `ls`, `grep` without its pattern, `cd`, `cp`, `git -C`, `node`, ...), plus redirections.
- Relative operands resolve from the hook's working directory when it is inside the repository.
- Outside the boundary ([isolation](../../anvil-core/isolation/overview.md)): `ask` with safe mode on; refused with safe mode off or `isolation.mode: deny`; `off` skips the check.
- Not responsible for secrets or destructive commands: the [security guard](../security_guard/overview.md) runs first.

# Public interface

<!-- anvil:outline:start -->
- `function` `check_isolation` - `crates/anvil-hooks/src/isolation.rs:137`
- `function` `takes_pattern` - `crates/anvil-hooks/src/isolation/operands.rs:43`
- `function` `operands` - `crates/anvil-hooks/src/isolation/operands.rs:48`
<!-- anvil:outline:end -->

# Invariants

- Commands and operands the guard cannot resolve (variables, piped file lists) pass, as in the other guards.
- `operands` decides which words are paths. The first operand of a searcher, `sed`, `awk`, or `jq` is its pattern or script, unless an option gives it (`-e`, `-f`, `-Pattern`, `findstr /c:`, or `rg --files`, which has none). Values of their other options (`-A 3`, `-F :`, `--arg a b`) and DOS switches (`/s`, `/MIR`) are not paths either. Getting one wrong refuses ordinary commands, or drops the real path and lets it through.
- The refusal names the folder and says how the user allows it (`isolation.allow`).
- The boundary is the session's project: the folder the host opened (`CLAUDE_PROJECT_DIR`, which Claude Code gives every hook), else the payload's `cwd`, with that project's `isolation` settings and safe mode. Claude Code reports the shell's current folder as `cwd`, so after a `cd` into one repository of an umbrella folder `cwd` alone made its siblings look like other projects, and read safe mode from the wrong repository. A hook routes a call on a file to the initialized repository holding the file (umbrella workspaces), so `root` alone would let a read of a sibling project that also runs Anvil through.

# Dependencies

`anvil-core::isolation` for the boundary, `safe_mode` for ask versus refuse, and the shell expander.

# Related

- [security_guard](../security_guard/overview.md)
- [isolation boundary](../../anvil-core/isolation/overview.md)
