---
type: Code Module
title: shell
description: "Shell command inspection shared by the hook guards: a quote-aware lexer, wrapper expansion, and the rules for destructive, cloud, infrastructure, container, SQL, and secret-file operations."
status: draft
generated:
  by: anvil/0.14.1
  at: "2026-12-15T03:31:51.249Z"
sources:
  - id: shell
    resource: "../../../../crates/anvil-hooks/src/shell/"
    title: crates/anvil-hooks/src/shell/**
    last_modified: "2026-12-14T10:23:04-04:00"
  - id: shell.rs
    resource: "../../../../crates/anvil-hooks/src/shell.rs"
    title: crates/anvil-hooks/src/shell.rs
    last_modified: "2026-12-01T16:51:17-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/shell/**
  - crates/anvil-hooks/src/shell.rs
x-anvil-synced-commit: 0527e2e6a3fa
x-anvil-synced-digest: 6305155c6a9b210c
---

# Purpose

A command such as `bash -c "cd x && rm -rf y"` hides what it runs; the guards need the actual invocations before they can judge them.

# Responsibilities

- `lex`: splits POSIX and PowerShell text into segments and nested scripts.
- `expand`: flattens wrappers, nested shells, and substitutions into invocations.
- `destructive`, `targets`, `worktree`: recursive deletions and whether they would destroy tracked or unsaved work.
- `cloud`, `cloud/infra`, `containers`, `sql`: destructive AWS, Google Cloud, Azure, Terraform, Pulumi, Kubernetes, container, and SQL operations.
- `secrets`: secret and credential files touched by file tools or commands.
- `destructive` also treats inline code that deletes recursively at a home-directory expression (`homedir()`, `Path.home()`, `expanduser(`, `process.env.HOME`...) as dangerous, without needing a path literal.

# Public interface

<!-- anvil:outline:start -->
- `module` `cloud` - `crates/anvil-hooks/src/shell.rs:3`
- `module` `destructive` - `crates/anvil-hooks/src/shell.rs:4`
- `module` `dirs` - `crates/anvil-hooks/src/shell.rs:5`
- `module` `expand` - `crates/anvil-hooks/src/shell.rs:6`
- `module` `lex` - `crates/anvil-hooks/src/shell.rs:7`
- `module` `secrets` - `crates/anvil-hooks/src/shell.rs:8`
- `module` `targets` - `crates/anvil-hooks/src/shell.rs:9`
- `module` `worktree` - `crates/anvil-hooks/src/shell.rs:10`
- `class` `Risk` - `crates/anvil-hooks/src/shell.rs:16`
- `method` `new` - `crates/anvil-hooks/src/shell.rs:22`
- `function` `command_name` - `crates/anvil-hooks/src/shell.rs:28`
- `function` `describe` - `crates/anvil-hooks/src/shell/cloud.rs:95`
- `function` `describe_docker` - `crates/anvil-hooks/src/shell/cloud/containers.rs:40`
- `function` `describe_standalone_compose` - `crates/anvil-hooks/src/shell/cloud/containers.rs:68`
- `function` `describe_cdk` - `crates/anvil-hooks/src/shell/cloud/infra.rs:79`
- `function` `describe_sam` - `crates/anvil-hooks/src/shell/cloud/infra.rs:83`
- `function` `describe_serverless` - `crates/anvil-hooks/src/shell/cloud/infra.rs:87`
- `function` `describe_kubectl` - `crates/anvil-hooks/src/shell/cloud/infra.rs:91`
- `function` `describe_helm` - `crates/anvil-hooks/src/shell/cloud/infra.rs:101`
- `function` `describe_terraform` - `crates/anvil-hooks/src/shell/cloud/infra.rs:107`
- `function` `describe_pulumi` - `crates/anvil-hooks/src/shell/cloud/infra.rs:122`
- `function` `describe_sls` - `crates/anvil-hooks/src/shell/cloud/infra.rs:130`
- `module` `sql` - `crates/anvil-hooks/src/shell/destructive.rs:12`
- `function` `describe` - `crates/anvil-hooks/src/shell/destructive.rs:60`
- `function` `describe_code` - `crates/anvil-hooks/src/shell/destructive.rs:82`
- `function` `describe_query` - `crates/anvil-hooks/src/shell/destructive.rs:91`
- `function` `bypasses_git_hooks` - `crates/anvil-hooks/src/shell/destructive.rs:100`
- `function` `split_git_subcommand` - `crates/anvil-hooks/src/shell/destructive.rs:132`
- `module` `access` - `crates/anvil-hooks/src/shell/destructive/sql.rs:3`
- `class` `Dialect` - `crates/anvil-hooks/src/shell/destructive/sql.rs:76`
- `class` `ClientCall` - `crates/anvil-hooks/src/shell/destructive/sql.rs:84`
- `function` `is_database_tool` - `crates/anvil-hooks/src/shell/destructive/sql.rs:91`
- `function` `client_call` - `crates/anvil-hooks/src/shell/destructive/sql.rs:105`
- `function` `client_access` - `crates/anvil-hooks/src/shell/destructive/sql.rs:165`
- `function` `query_access` - `crates/anvil-hooks/src/shell/destructive/sql.rs:186`
- `function` `describe_client_write` - `crates/anvil-hooks/src/shell/destructive/sql.rs:207`
- `function` `describe_invocation` - `crates/anvil-hooks/src/shell/destructive/sql.rs:215`
- `function` `describe_text` - `crates/anvil-hooks/src/shell/destructive/sql.rs:230`
- `class` `Access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:7`
- `function` `sql_access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:253`
- `function` `mongo_access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:268`
- `function` `redis_access` - `crates/anvil-hooks/src/shell/destructive/sql/access.rs:282`
- `function` `with_dirs` - `crates/anvil-hooks/src/shell/dirs.rs:12`
- `function` `resolve` - `crates/anvil-hooks/src/shell/dirs.rs:32`
- `class` `Invocation` - `crates/anvil-hooks/src/shell/expand.rs:68`
- `class` `Expansion` - `crates/anvil-hooks/src/shell/expand.rs:90`
- `function` `is_inert_text_command` - `crates/anvil-hooks/src/shell/expand.rs:99`
- `function` `is_search_command` - `crates/anvil-hooks/src/shell/expand.rs:106`
- `function` `expand` - `crates/anvil-hooks/src/shell/expand.rs:123`
- `function` `expand_posix` - `crates/anvil-hooks/src/shell/expand.rs:130`
- `function` `expand_powershell` - `crates/anvil-hooks/src/shell/expand.rs:135`
- `function` `string_literals` - `crates/anvil-hooks/src/shell/expand.rs:594`
- `class` `Segment` - `crates/anvil-hooks/src/shell/lex.rs:5`
- `class` `Script` - `crates/anvil-hooks/src/shell/lex.rs:21`
- `function` `parse` - `crates/anvil-hooks/src/shell/lex.rs:27`
- `function` `parse_posix` - `crates/anvil-hooks/src/shell/lex.rs:34`
- `function` `is_secret_file` - `crates/anvil-hooks/src/shell/secrets.rs:83`
- `function` `describe` - `crates/anvil-hooks/src/shell/secrets.rs:98`
- `function` `describe_code` - `crates/anvil-hooks/src/shell/secrets.rs:105`
- `function` `is_dangerous` - `crates/anvil-hooks/src/shell/targets.rs:36`
- ... and 2 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- `destructive/sql/access` reads database text per statement, ignoring comments and string literals: `Read` only when every statement is a known read (transactions and session settings do not count), `Write` with what it changes as soon as one statement writes, else `Unknown`; `sql::client_call` pulls the statements out of a client's options (`-c`, `-e`, `--eval`, positional SQL for `sqlite3`/`duckdb`, `redis-cli` words, stdin) and its script files.
- Deleting ignored, regenerable output (`node_modules`, `target`) is routine; deleting files git tracks or has not saved is destructive.
- `dirs::with_dirs` gives each invocation the directory it runs in: a top-level `cd` moves the ones after it, Git Bash drive paths (`/c/x`) resolve to `C:/x`, and an unreadable target (`cd`, `cd -`, `cd ~`) keeps the directory.
- `lex::parse_posix` and `expand::expand_posix` read `\"` as an escaped quote at the top level only; nested scripts keep the cautious reading.
- `expand::expand_powershell` and the scripts of `powershell -Command`/`pwsh -c`/`iex` use the PowerShell dialect: a `$var` statement is an expression, so the dynamic-program risk comes only from the call and dot-source operators (`& $x`, `. $x`).

# Dependencies

`anvil-core`.

# Related

- [security_guard](../security_guard/overview.md)
- [roles](../roles/overview.md)
