---
type: Code Module
title: shell
description: "Shell command inspection shared by the hook guards: a quote-aware lexer, wrapper expansion, and the rules for destructive, cloud, infrastructure, container, SQL, and secret-file operations."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:14:26.544Z"
sources:
  - id: shell
    resource: "../../../../crates/anvil-hooks/src/shell/"
    title: crates/anvil-hooks/src/shell/**
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: shell.rs
    resource: "../../../../crates/anvil-hooks/src/shell.rs"
    title: crates/anvil-hooks/src/shell.rs
    last_modified: "2026-12-21T19:22:56-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/shell/**
  - crates/anvil-hooks/src/shell.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 73624428aec52654
---

# Purpose

A command such as `bash -c "cd x && rm -rf y"` hides what it runs; the guards need the actual invocations before they can judge them.

# Responsibilities

- `lex`: splits POSIX and PowerShell text into segments and nested scripts, and numbers the `( ... )` subshells around each segment.
- `expand`: flattens wrappers, nested shells, substitutions and `ForEach-Object` blocks into invocations, each with its depth and the shells around it (`scope`). `expand/inline` reads what inline source starts, whether it is one line of text (`os.system("rm -rf ~")`) or a list of arguments (`subprocess.run(["rm", "-rf", "/"])`); `expand/download` finds code that arrives from the network and runs in the same line, piped, substituted, evaluated or saved first.
- `dirs`: the directory each invocation runs in, followed through `cd`, `pushd`/`popd`, `cd -`, `~`, subshells and `eval`; a directory only the shell knows is `None`. `writes` (with `cmdlets`) lists the paths an invocation writes. Every guard that judges paths uses these two.
- `git`: the subcommand past the global options, and the commands that discard work, lose history or skip hooks.
- `destructive`: one entry point over `deletion` (recursive and bulk deletions, `find`, mirroring copies, permissions), `listing` (what a deletion fed by a pipe reaches), `disk`, `code` (inline interpreter source) and `sql`. `targets::Site` says how far a path goes from where the command runs: routine, the working tree, or outside; `worktree` counts the tracked or unsaved files under it.
- `cloud`, `cloud/infra`, `cloud/containers`, `cloud/hosted`: destructive AWS, Google Cloud, Azure, Terraform, Pulumi, Kubernetes, container and hosted-service (GitHub, Vercel, Fly, Heroku, Supabase, npm...) operations.
- `secrets`: files that hold credentials (`secrets/files`) and commands that print one (`secrets/printers`); a token captured in a variable or piped into the program that needs it is routine.
- `outbound`: what leaves the machine, split into `hosts`, `uploads`, `publish` and `remotes`.
- `Risk::catastrophic` marks what nothing can bring back (a disk, a home, the working tree, anything outside the repository). The guard refuses it even while safe mode is off.

# Public interface

<!-- anvil:outline:start -->
- `module` `cloud` - `crates/anvil-hooks/src/shell.rs:3`
- `module` `destructive` - `crates/anvil-hooks/src/shell.rs:5`
- `module` `dirs` - `crates/anvil-hooks/src/shell.rs:6`
- `module` `expand` - `crates/anvil-hooks/src/shell.rs:7`
- `module` `git` - `crates/anvil-hooks/src/shell.rs:8`
- `module` `lex` - `crates/anvil-hooks/src/shell.rs:9`
- `module` `outbound` - `crates/anvil-hooks/src/shell.rs:10`
- `module` `secrets` - `crates/anvil-hooks/src/shell.rs:11`
- `module` `targets` - `crates/anvil-hooks/src/shell.rs:12`
- `module` `worktree` - `crates/anvil-hooks/src/shell.rs:13`
- `module` `writes` - `crates/anvil-hooks/src/shell.rs:14`
- `class` `Risk` - `crates/anvil-hooks/src/shell.rs:20`
- `method` `new` - `crates/anvil-hooks/src/shell.rs:29`
- `method` `catastrophic` - `crates/anvil-hooks/src/shell.rs:33`
- `function` `command_name` - `crates/anvil-hooks/src/shell.rs:39`
- `function` `describe` - `crates/anvil-hooks/src/shell/cloud.rs:96`
- `function` `describe_docker` - `crates/anvil-hooks/src/shell/cloud/containers.rs:40`
- `function` `describe_standalone_compose` - `crates/anvil-hooks/src/shell/cloud/containers.rs:68`
- `function` `is_hosted` - `crates/anvil-hooks/src/shell/cloud/hosted.rs:79`
- `function` `describe` - `crates/anvil-hooks/src/shell/cloud/hosted.rs:84`
- `function` `describe_registry` - `crates/anvil-hooks/src/shell/cloud/hosted.rs:123`
- `function` `describe_cdk` - `crates/anvil-hooks/src/shell/cloud/infra.rs:79`
- `function` `describe_sam` - `crates/anvil-hooks/src/shell/cloud/infra.rs:83`
- `function` `describe_serverless` - `crates/anvil-hooks/src/shell/cloud/infra.rs:87`
- `function` `describe_kubectl` - `crates/anvil-hooks/src/shell/cloud/infra.rs:91`
- `function` `describe_helm` - `crates/anvil-hooks/src/shell/cloud/infra.rs:101`
- `function` `describe_terraform` - `crates/anvil-hooks/src/shell/cloud/infra.rs:107`
- `function` `describe_pulumi` - `crates/anvil-hooks/src/shell/cloud/infra.rs:122`
- `function` `describe_sls` - `crates/anvil-hooks/src/shell/cloud/infra.rs:130`
- `function` `powershell_writes` - `crates/anvil-hooks/src/shell/cmdlets.rs:42`
- `module` `sql` - `crates/anvil-hooks/src/shell/destructive.rs:7`
- `function` `describe` - `crates/anvil-hooks/src/shell/destructive.rs:19`
- `function` `describe_method` - `crates/anvil-hooks/src/shell/destructive.rs:45`
- `function` `describe_query` - `crates/anvil-hooks/src/shell/destructive.rs:57`
- `function` `describe` - `crates/anvil-hooks/src/shell/destructive/code.rs:49`
- `function` `describe` - `crates/anvil-hooks/src/shell/destructive/deletion.rs:45`
- `function` `describe_method` - `crates/anvil-hooks/src/shell/destructive/deletion.rs:69`
- `function` `expand_braces` - `crates/anvil-hooks/src/shell/destructive/deletion.rs:251`
- `function` `describe` - `crates/anvil-hooks/src/shell/destructive/disk.rs:59`
- `class` `Listing` - `crates/anvil-hooks/src/shell/destructive/listing.rs:32`
- `method` `of` - `crates/anvil-hooks/src/shell/destructive/listing.rs:41`
- `module` `access` - `crates/anvil-hooks/src/shell/destructive/sql.rs:3`
- `class` `Dialect` - `crates/anvil-hooks/src/shell/destructive/sql.rs:76`
- `class` `ClientCall` - `crates/anvil-hooks/src/shell/destructive/sql.rs:84`
- `function` `is_database_tool` - `crates/anvil-hooks/src/shell/destructive/sql.rs:91`
- `function` `client_call` - `crates/anvil-hooks/src/shell/destructive/sql.rs:105`
- `function` `client_access` - `crates/anvil-hooks/src/shell/destructive/sql.rs:165`
- `function` `query_access` - `crates/anvil-hooks/src/shell/destructive/sql.rs:186`
- `function` `describe_client_write` - `crates/anvil-hooks/src/shell/destructive/sql.rs:207`
- `function` `describe_invocation` - `crates/anvil-hooks/src/shell/destructive/sql.rs:216`
- `function` `describe_text` - `crates/anvil-hooks/src/shell/destructive/sql.rs:234`
- `class` `Access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:7`
- `function` `sql_access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:253`
- `function` `mongo_access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:268`
- `function` `redis_access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:282`
- `function` `with_directories` - `crates/anvil-hooks/src/shell/dirs.rs:18`
- `function` `with_dirs` - `crates/anvil-hooks/src/shell/dirs.rs:31`
- `function` `resolve` - `crates/anvil-hooks/src/shell/dirs.rs:46`
- `function` `join` - `crates/anvil-hooks/src/shell/dirs.rs:60`
- `function` `clean` - `crates/anvil-hooks/src/shell/dirs.rs:74`
- ... and 55 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- `destructive/sql/access` reads database text per statement, ignoring comments and string literals: `Read` only when every statement is a known read (transactions and session settings do not count), `Write` with what it changes as soon as one statement writes, else `Unknown`; `sql::client_call` pulls the statements out of a client's options (`-c`, `-e`, `--eval`, positional SQL for `sqlite3`/`duckdb`, `redis-cli` words, stdin) and its script files.
- Deleting ignored, regenerable output (`node_modules`, `target`) is routine; deleting files git tracks or has not saved is destructive.
- `dirs::with_dirs` gives each invocation the directory it runs in: a top-level `cd` moves the ones after it, Git Bash drive paths (`/c/x`) resolve to `C:/x`, and an unreadable target (`cd`, `cd -`, `cd ~`) keeps the directory.
- `lex::parse_posix` and `expand::expand_posix` read `\"` as an escaped quote at the top level only; nested scripts keep the cautious reading.
- Every word after a wrapper may be the program (`sudo -u bob ls`), so `expand` yields them all and marks
  them `wrapped`. A rule that reads argument text uses `own_arguments`, which stops where a program that
  only shows text starts and leaves out a script expanded on its own.
- `expand::expand_powershell` and the scripts of `powershell -Command`/`pwsh -c`/`iex` use the PowerShell dialect: a `$var` statement is an expression, so the dynamic-program risk comes only from the call and dot-source operators (`& $x`, `. $x`).

# Dependencies

`anvil-core`.

# Related

- [security_guard](../security_guard/overview.md)
- [roles](../roles/overview.md)
