---
type: Code Module
title: maven
description: "2 source files, 9 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:10.703Z"
x-anvil-paths:
  - crates/anvil-deps/src/maven/**
  - crates/anvil-deps/src/maven.rs
x-anvil-synced-commit: db88ea78dc1b
---
# maven

## Purpose

2 source files, 9 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `google` - `crates/anvil-deps/src/maven.rs:3`
- `function` `parse_libs_versions_toml` - `crates/anvil-deps/src/maven.rs:21`
- `function` `parse_build_gradle_kts` - `crates/anvil-deps/src/maven.rs:52`
- `function` `parse_build_gradle` - `crates/anvil-deps/src/maven.rs:57`
- `function` `fetch_maven` - `crates/anvil-deps/src/maven.rs:98`
- `function` `parse_maven_search_json` - `crates/anvil-deps/src/maven.rs:124`
- `function` `is_google_maven_group` - `crates/anvil-deps/src/maven/google.rs:10`
- `function` `fetch_google_maven` - `crates/anvil-deps/src/maven/google.rs:18`
- `function` `parse_google_maven_metadata_xml` - `crates/anvil-deps/src/maven/google.rs:32`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
