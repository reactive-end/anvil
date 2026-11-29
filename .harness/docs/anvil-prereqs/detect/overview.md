---
type: Code Module
title: detect
description: "8 source files, 22 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:15.211Z"
x-anvil-paths:
  - crates/anvil-prereqs/src/detect/**
  - crates/anvil-prereqs/src/detect.rs
x-anvil-synced-commit: db88ea78dc1b
---
# detect

## Purpose

8 source files, 22 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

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

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
