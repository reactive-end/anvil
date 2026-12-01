---
type: Code Module
title: maven
description: "Maven dependencies: parses `build.gradle*` and `libs.versions.toml`, and fetches metadata from Maven Central with Google Maven as fallback."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:21.981Z"
sources:
  - id: maven
    resource: "../../../../crates/anvil-deps/src/maven/"
    title: crates/anvil-deps/src/maven/**
    last_modified: "2026-11-27T15:26:14-04:00"
  - id: maven.rs
    resource: "../../../../crates/anvil-deps/src/maven.rs"
    title: crates/anvil-deps/src/maven.rs
    last_modified: "2026-11-27T15:26:14-04:00"
x-anvil-paths:
  - crates/anvil-deps/src/maven/**
  - crates/anvil-deps/src/maven.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Android and Kotlin projects declare dependencies in Gradle files and pull many from Google's repository, which Maven Central does not serve.

# Responsibilities

- Gradle and version-catalog parsing, Maven Central lookups.
- `google`: the `dl.google.com` `maven-metadata.xml` fallback.

# Public interface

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

# Invariants

- Google Maven is asked only when Maven Central has no answer.

# Dependencies

The `http` client of `anvil-deps`.

# Related

- [audit](../audit/overview.md)
