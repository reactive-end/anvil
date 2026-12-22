---
type: Code Module
title: compressor
description: "Token-bounded compression of build, test, and lint output for `anvil run`: one line on success, a capped failure summary otherwise, raw log archived."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:39.896Z"
sources:
  - id: compressor
    resource: "../../../../crates/anvil-core/src/compressor/"
    title: crates/anvil-core/src/compressor/**
    last_modified: "2026-12-12T18:31:51-04:00"
  - id: compressor.rs
    resource: "../../../../crates/anvil-core/src/compressor.rs"
    title: crates/anvil-core/src/compressor.rs
    last_modified: "2026-12-12T18:31:51-04:00"
x-anvil-paths:
  - crates/anvil-core/src/compressor/**
  - crates/anvil-core/src/compressor.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: df34420291f6dc26
---

# Purpose

Raw tool output floods an agent's context; each parser keeps what a failure needs (file, line, message) and archives the full log under `.harness/.state/logs/`.

# Responsibilities

- `compressor.rs`: command detection, compression, and raw log archival.
- Parsers per tool family: Cargo/rustc/clippy, TypeScript (`tsc`, `ngc`, `vue-tsc`), Vitest/Jest, ESLint/Biome, Pytest/Ruff, PHP (PHPStan, Psalm, PHPUnit, Pest, Pint), Dart/Flutter, Gradle/Kotlin, Godot, SonarQube, and a generic fallback.
- `shorten`: cuts any long text to its first lines, the lines that report an error, and its last lines, with a marker naming the full log in `.harness/.state/logs/`; used by the `PostToolUse` hook for long shell output and by the MCP `check` tool.

# Public interface

<!-- anvil:outline:start -->
- `module` `cargo` - `crates/anvil-core/src/compressor.rs:3`
- `module` `dart_flutter` - `crates/anvil-core/src/compressor.rs:4`
- `module` `eslint_biome` - `crates/anvil-core/src/compressor.rs:5`
- `module` `generic` - `crates/anvil-core/src/compressor.rs:6`
- `module` `godot` - `crates/anvil-core/src/compressor.rs:7`
- `module` `gradle_kotlin` - `crates/anvil-core/src/compressor.rs:8`
- `module` `php` - `crates/anvil-core/src/compressor.rs:9`
- `module` `pytest_ruff` - `crates/anvil-core/src/compressor.rs:10`
- `module` `shorten` - `crates/anvil-core/src/compressor.rs:11`
- `module` `sonar` - `crates/anvil-core/src/compressor.rs:12`
- `module` `tsc` - `crates/anvil-core/src/compressor.rs:13`
- `module` `vitest_jest` - `crates/anvil-core/src/compressor.rs:14`
- `constant` `DEFAULT_MAX_LINES` - `crates/anvil-core/src/compressor.rs:28`
- `constant` `DEFAULT_MAX_TOKENS` - `crates/anvil-core/src/compressor.rs:29`
- `function` `compress_output` - `crates/anvil-core/src/compressor.rs:33`
- `function` `strip_ansi` - `crates/anvil-core/src/compressor.rs:84`
- `function` `select_parser` - `crates/anvil-core/src/compressor.rs:95`
- `function` `pass_output` - `crates/anvil-core/src/compressor.rs:116`
- `function` `fail_output` - `crates/anvil-core/src/compressor.rs:120`
- `function` `cap_lines` - `crates/anvil-core/src/compressor.rs:141`
- `class` `CargoParser` - `crates/anvil-core/src/compressor/cargo.rs:10`
- `class` `DartFlutterParser` - `crates/anvil-core/src/compressor/dart_flutter.rs:10`
- `class` `EslintBiomeParser` - `crates/anvil-core/src/compressor/eslint_biome.rs:10`
- `class` `GenericParser` - `crates/anvil-core/src/compressor/generic.rs:6`
- `class` `GodotParser` - `crates/anvil-core/src/compressor/godot.rs:6`
- `class` `GradleKotlinParser` - `crates/anvil-core/src/compressor/gradle_kotlin.rs:10`
- `class` `PhpParser` - `crates/anvil-core/src/compressor/php.rs:10`
- `class` `PytestRuffParser` - `crates/anvil-core/src/compressor/pytest_ruff.rs:10`
- `class` `ShortenedOutput` - `crates/anvil-core/src/compressor/shorten.rs:17`
- `function` `shorten_long_output` - `crates/anvil-core/src/compressor/shorten.rs:26`
- `class` `SonarParser` - `crates/anvil-core/src/compressor/sonar.rs:6`
- `class` `TscParser` - `crates/anvil-core/src/compressor/tsc.rs:10`
- `class` `VitestJestParser` - `crates/anvil-core/src/compressor/vitest_jest.rs:6`
<!-- anvil:outline:end -->

# Invariants

- A pass is a single line; a failure keeps at most the configured number of lines, and the raw log path is always reported.
- A command killed by its timeout is reported as a timeout, not as a plain failure.
- A tool that did not run is neither: its result carries a `SkipReason` (see [traits](../traits/overview.md)).
- `shorten` writes the full text to the log before it cuts anything, so nothing is lost; output within the limits is returned untouched.

# Dependencies

`proc_util` (bounded subprocess execution) and the shared traits of `anvil-core`.

# Related

- [diff_grep](../diff_grep/overview.md)
- [sonar](../sonar/overview.md)
