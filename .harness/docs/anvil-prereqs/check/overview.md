---
type: Code Module
title: check
description: "Runs a project's prerequisite set against the machine: tools and versions, env files and variables, required paths, MCP servers, custom checks, and a secret-hygiene scan."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:27.303Z"
sources:
  - id: check
    resource: "../../../../crates/anvil-prereqs/src/check/"
    title: crates/anvil-prereqs/src/check/**
    last_modified: "2026-11-27T16:21:25-04:00"
  - id: check.rs
    resource: "../../../../crates/anvil-prereqs/src/check.rs"
    title: crates/anvil-prereqs/src/check.rs
    last_modified: "2026-11-27T16:21:25-04:00"
x-anvil-paths:
  - crates/anvil-prereqs/src/check/**
  - crates/anvil-prereqs/src/check.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

A new machine fails in confusing ways when a tool or env file is missing; `anvil prereqs check` says exactly what is missing and how to fix it.

# Responsibilities

- `check.rs`: runs the set and collects the report.
- `tools`: installed and within the version constraint.
- `files`: env files, environment variables, and required paths.
- `mcp`: servers declared in `.mcp.json` (resolvable command, portable path, maintained package, no inline credentials).
- `custom`: user commands that must exit 0.
- `secrets`: connection strings with embedded passwords in agent configs and helper scripts.

# Public interface

<!-- anvil:outline:start -->
- `class` `CheckOptions` - `crates/anvil-prereqs/src/check.rs:20`
- `class` `Ctx` - `crates/anvil-prereqs/src/check.rs:34`
- `method` `dir_of` - `crates/anvil-prereqs/src/check.rs:42`
- `function` `check` - `crates/anvil-prereqs/src/check.rs:51`
- `function` `failure_status` - `crates/anvil-prereqs/src/check.rs:73`
- `function` `check_custom` - `crates/anvil-prereqs/src/check/custom.rs:11`
- `function` `check_env_files` - `crates/anvil-prereqs/src/check/files.rs:11`
- `function` `check_env_vars` - `crates/anvil-prereqs/src/check/files.rs:39`
- `function` `check_paths` - `crates/anvil-prereqs/src/check/files.rs:59`
- `function` `check_mcp` - `crates/anvil-prereqs/src/check/mcp.rs:42`
- `function` `scan` - `crates/anvil-prereqs/src/check/secrets.rs:22`
- `function` `check_tools` - `crates/anvil-prereqs/src/check/tools.rs:15`
<!-- anvil:outline:end -->

# Invariants

- Credentials are never printed: findings carry only `file:line` and `scheme://host`.

# Dependencies

The probes, host, hints, and report of `anvil-prereqs`, and `anvil-core` config.

# Related

- [detect](../detect/overview.md)
