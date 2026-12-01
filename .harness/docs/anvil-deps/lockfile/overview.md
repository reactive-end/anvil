---
type: Code Module
title: lockfile
description: "Resolves manifest requirements to the exact versions the lockfile pins, so OSV advisories are checked against the version actually built."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:21.682Z"
sources:
  - id: lockfile
    resource: "../../../../crates/anvil-deps/src/lockfile/"
    title: crates/anvil-deps/src/lockfile/**
    last_modified: "2026-11-27T15:26:14-04:00"
  - id: lockfile.rs
    resource: "../../../../crates/anvil-deps/src/lockfile.rs"
    title: crates/anvil-deps/src/lockfile.rs
    last_modified: "2026-11-29T11:18:41-04:00"
x-anvil-paths:
  - crates/anvil-deps/src/lockfile/**
  - crates/anvil-deps/src/lockfile.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

OSV answers precisely only for concrete versions; a requirement such as `regex = "1"` would match advisories that cannot affect the locked version.

# Responsibilities

- Finds the lockfile next to a manifest and maps each package to its locked versions.
- `formats`: parsers for `Cargo.lock`, `package-lock.json`/`npm-shrinkwrap.json`, `pnpm-lock.yaml`, and the other supported formats.

# Public interface

<!-- anvil:outline:start -->
- `function` `resolve_specs` - `crates/anvil-deps/src/lockfile.rs:116`
- `typealias` `LockedVersions` - `crates/anvil-deps/src/lockfile/formats.rs:8`
- `function` `parse_cargo_lock` - `crates/anvil-deps/src/lockfile/formats.rs:23`
- `function` `parse_python_lock` - `crates/anvil-deps/src/lockfile/formats.rs:43`
- `function` `normalize_pypi_name` - `crates/anvil-deps/src/lockfile/formats.rs:60`
- `function` `parse_composer_lock` - `crates/anvil-deps/src/lockfile/formats.rs:75`
- `function` `parse_npm_lock` - `crates/anvil-deps/src/lockfile/formats.rs:97`
- `function` `parse_yarn_lock` - `crates/anvil-deps/src/lockfile/formats.rs:141`
- `function` `parse_pnpm_lock` - `crates/anvil-deps/src/lockfile/formats.rs:173`
- `function` `parse_pubspec_lock` - `crates/anvil-deps/src/lockfile/formats.rs:197`
- `function` `parse_gradle_lockfile` - `crates/anvil-deps/src/lockfile/formats.rs:229`
<!-- anvil:outline:end -->

# Invariants

- Without a lockfile the requirement is used as written.

# Dependencies

The `osv` client and the models of `anvil-deps`.

# Related

- [audit](../audit/overview.md)
