---
type: Code Module
title: compressor
description: "12 source files, 30 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:07.155Z"
x-anvil-paths:
  - crates/anvil-core/src/compressor/**
  - crates/anvil-core/src/compressor.rs
x-anvil-synced-commit: db88ea78dc1b
---
# compressor

## Purpose

12 source files, 30 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `cargo` - `crates/anvil-core/src/compressor.rs:3`
- `module` `dart_flutter` - `crates/anvil-core/src/compressor.rs:4`
- `module` `eslint_biome` - `crates/anvil-core/src/compressor.rs:5`
- `module` `generic` - `crates/anvil-core/src/compressor.rs:6`
- `module` `godot` - `crates/anvil-core/src/compressor.rs:7`
- `module` `gradle_kotlin` - `crates/anvil-core/src/compressor.rs:8`
- `module` `php` - `crates/anvil-core/src/compressor.rs:9`
- `module` `pytest_ruff` - `crates/anvil-core/src/compressor.rs:10`
- `module` `sonar` - `crates/anvil-core/src/compressor.rs:11`
- `module` `tsc` - `crates/anvil-core/src/compressor.rs:12`
- `module` `vitest_jest` - `crates/anvil-core/src/compressor.rs:13`
- `constant` `DEFAULT_MAX_LINES` - `crates/anvil-core/src/compressor.rs:27`
- `constant` `DEFAULT_MAX_TOKENS` - `crates/anvil-core/src/compressor.rs:28`
- `function` `compress_output` - `crates/anvil-core/src/compressor.rs:32`
- `function` `strip_ansi` - `crates/anvil-core/src/compressor.rs:83`
- `function` `select_parser` - `crates/anvil-core/src/compressor.rs:94`
- `function` `pass_output` - `crates/anvil-core/src/compressor.rs:115`
- `function` `fail_output` - `crates/anvil-core/src/compressor.rs:128`
- `function` `cap_lines` - `crates/anvil-core/src/compressor.rs:148`
- `class` `CargoParser` - `crates/anvil-core/src/compressor/cargo.rs:10`
- `class` `DartFlutterParser` - `crates/anvil-core/src/compressor/dart_flutter.rs:10`
- `class` `EslintBiomeParser` - `crates/anvil-core/src/compressor/eslint_biome.rs:10`
- `class` `GenericParser` - `crates/anvil-core/src/compressor/generic.rs:6`
- `class` `GodotParser` - `crates/anvil-core/src/compressor/godot.rs:6`
- `class` `GradleKotlinParser` - `crates/anvil-core/src/compressor/gradle_kotlin.rs:10`
- `class` `PhpParser` - `crates/anvil-core/src/compressor/php.rs:10`
- `class` `PytestRuffParser` - `crates/anvil-core/src/compressor/pytest_ruff.rs:10`
- `class` `SonarParser` - `crates/anvil-core/src/compressor/sonar.rs:6`
- `class` `TscParser` - `crates/anvil-core/src/compressor/tsc.rs:10`
- `class` `VitestJestParser` - `crates/anvil-core/src/compressor/vitest_jest.rs:6`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
