---
type: Code Module
title: detect
description: "Detects what a project needs from the files it already has: manifests, lockfiles, and version pins for Node, Python, JVM/Android/iOS, Rust, Go, Dart, PHP, and infrastructure."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:27.609Z"
sources:
  - id: detect
    resource: "../../../../crates/anvil-prereqs/src/detect/"
    title: crates/anvil-prereqs/src/detect/**
    last_modified: "2026-11-27T16:21:25-04:00"
  - id: detect.rs
    resource: "../../../../crates/anvil-prereqs/src/detect.rs"
    title: crates/anvil-prereqs/src/detect.rs
    last_modified: "2026-11-27T16:21:25-04:00"
x-anvil-paths:
  - crates/anvil-prereqs/src/detect/**
  - crates/anvil-prereqs/src/detect.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Listing prerequisites by hand goes stale; reading them from the project keeps `anvil prereqs` accurate as the project changes.

# Responsibilities

- `detect.rs`: walks the project and merges the findings.
- `node`, `python`, `jvm`, `langs`: runtimes, package managers, SDKs, and installed dependencies per ecosystem.
- `pins`: `.tool-versions` and `mise.toml`.
- `infra`: Terraform, Docker Compose and its database clients, SonarQube, GitHub, and cloud CLIs.
- `extras`: env file pairs and MCP server declarations.

# Public interface

<!-- anvil:outline:start -->
- `function` `detect` - `crates/anvil-prereqs/src/detect.rs:22`
- `class` `Scan` - `crates/anvil-prereqs/src/detect.rs:58`
- `method` `subrepo` - `crates/anvil-prereqs/src/detect.rs:77`
- `method` `read` - `crates/anvil-prereqs/src/detect.rs:81`
- `method` `in_cargo_workspace` - `crates/anvil-prereqs/src/detect.rs:86`
- `method` `has` - `crates/anvil-prereqs/src/detect.rs:94`
- `method` `src` - `crates/anvil-prereqs/src/detect.rs:99`
- `method` `tool` - `crates/anvil-prereqs/src/detect.rs:105`
- `method` `tool_with_hint` - `crates/anvil-prereqs/src/detect.rs:110`
- `method` `env_var` - `crates/anvil-prereqs/src/detect.rs:137`
- `method` `path` - `crates/anvil-prereqs/src/detect.rs:152`
- `method` `custom` - `crates/anvil-prereqs/src/detect.rs:159`
- `method` `find_files` - `crates/anvil-prereqs/src/detect.rs:168`
- `method` `rel_of` - `crates/anvil-prereqs/src/detect.rs:192`
- `function` `run` - `crates/anvil-prereqs/src/detect/extras.rs:10`
- `function` `run` - `crates/anvil-prereqs/src/detect/infra.rs:23`
- `function` `run` - `crates/anvil-prereqs/src/detect/jvm.rs:19`
- `function` `run` - `crates/anvil-prereqs/src/detect/langs.rs:9`
- `function` `run` - `crates/anvil-prereqs/src/detect/node.rs:11`
- `function` `run` - `crates/anvil-prereqs/src/detect/pins.rs:5`
- `function` `pin_version` - `crates/anvil-prereqs/src/detect/pins.rs:53`
- `function` `run` - `crates/anvil-prereqs/src/detect/python.rs:9`
<!-- anvil:outline:end -->

# Invariants

- `anvil prereqs detect --write` rewrites only the `detected` list; the user's overrides are never touched.

# Dependencies

The probes and project model of `anvil-prereqs`, and `anvil-core` config.

# Related

- [check](../check/overview.md)
