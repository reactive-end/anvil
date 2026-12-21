---
type: Code Module
title: isolation
description: "PreToolUse isolation guard: a tool call whose path leaves the repository asks the user, or is refused with safe mode off."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:21:36.605Z"
sources:
  - id: isolation.rs
    resource: "../../../../crates/anvil-hooks/src/isolation.rs"
    title: crates/anvil-hooks/src/isolation.rs
    last_modified: "2026-12-18T09:53:30-04:00"
  - id: isolation
    resource: "../../../../crates/anvil-hooks/src/isolation/"
    title: crates/anvil-hooks/src/isolation/**
    last_modified: "2026-12-15T00:41:29-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/isolation.rs
  - crates/anvil-hooks/src/isolation/**
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: da6ad3158049e826
---

# Purpose

Asked to build a login, an agent may go looking in a sibling project for one to copy. This guard stops a session at its repository's edge: file tools, path-taking shell commands, and filesystem MCP tools that reach another project need the user.

# Responsibilities

- Paths of Claude Code and Antigravity file tools (`Read`, `Edit`, `Grep`, `Glob`, `view_file`, `grep_search`, ...), of filesystem MCP servers, and what shell programs touch: the operands of those that read, list, search, change into, or run a path (`cat`, `ls`, `grep` without its pattern, `cd`, `node`, ...), every path a command writes (`shell::writes`: `rm`, `mkdir`, `tee`, `git clone`, `curl -o`, redirections), and the folder an option sends a program to (`git -C`, `npm --prefix`, `cargo --manifest-path`; `operands::working_folders`).
- Relative operands resolve from the directory their command runs in (`shell::dirs`), starting at the hook's working directory when it is inside the boundary. After a `cd` only the shell can follow, only absolute paths are judged.
- Outside the boundary ([isolation](../../anvil-core/isolation/overview.md)): `ask` with safe mode on; refused with safe mode off or `isolation.mode: deny`; `off` skips the check.
- Not responsible for secrets or destructive commands: the [security guard](../security_guard/overview.md) runs first.

# Public interface

<!-- anvil:outline:start -->
- `function` `check_isolation` - `crates/anvil-hooks/src/isolation.rs:138`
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
