---
type: Code Module
title: self_update
description: "anvil update: install the latest GitHub release in place of the running binary, by hand, or unasked once a day when the user chose `auto`; SessionStart says when a newer one exists."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:43.911Z"
sources:
  - id: self_update.rs
    resource: "../../../../crates/anvil-core/src/self_update.rs"
    title: crates/anvil-core/src/self_update.rs
    last_modified: "2026-11-30T11:08:54-04:00"
  - id: self_update.rs-2
    resource: "../../../../crates/anvil-core/src/config/self_update.rs"
    title: crates/anvil-core/src/config/self_update.rs
    last_modified: "2026-11-30T10:00:50-04:00"
  - id: update.rs
    resource: "../../../../crates/anvil-cli/src/commands/update.rs"
    title: crates/anvil-cli/src/commands/update.rs
    last_modified: "2026-11-30T18:31:13-04:00"
  - id: update
    resource: "../../../../crates/anvil-cli/src/commands/update/"
    title: crates/anvil-cli/src/commands/update/**
    last_modified: "2026-11-30T10:00:50-04:00"
x-anvil-paths:
  - crates/anvil-core/src/self_update.rs
  - crates/anvil-core/src/config/self_update.rs
  - crates/anvil-cli/src/commands/update.rs
  - crates/anvil-cli/src/commands/update/**
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: cef8db42d97a313d
---

# Purpose

Anvil ships as GitHub releases (`reactive-end/anvil`). Without a self update every machine stayed on whatever version was installed by hand. `anvil update` installs the latest release in place of the running binary, and the `SessionStart` hook says when a newer one exists. Installing it unasked is opt-in: the checksum an archive is checked against is published in the same release, so it proves the download is intact, not who built it.

# Responsibilities

- `anvil_core::self_update`: HTTP fetch with timeouts and a size cap, SHA-256 verification, unpacking (tar.gz with `tar -xzf` on Linux and macOS; zip with Windows' own `System32	ar.exe`, then PowerShell `Expand-Archive`, `unzip`, and plain `tar`, never trusting the first `tar` on `PATH`, which under Git Bash is GNU tar and cannot read zip), and the staged binary swap with cleanup of binaries moved aside.
- `anvil_core::config::self_update`: `UpdateMode` (`notify` default, `auto`, `off`) stored as `update.mode` in `~/.anvil/config.json`.
- `anvil-cli` `commands/update`: release JSON, version comparison, this platform's target triple and asset names (`release.rs`), `~/.anvil/update-state.json` (`state.rs`), the `anvil update [--check|--mode]` command, the hidden `--background` run, and `session_notice()` for `SessionStart`.
- Not responsible for building or publishing releases (the CI `release` job does that, and attests each archive so `gh attestation verify` can prove which workflow built it).

# Public interface

<!-- anvil:outline:start -->
- `function` `execute` - `crates/anvil-cli/src/commands/update.rs:26`
- `function` `session_notice` - `crates/anvil-cli/src/commands/update.rs:64`
- `class` `Version` - `crates/anvil-cli/src/commands/update/release.rs:9`
- `method` `parse` - `crates/anvil-cli/src/commands/update/release.rs:13`
- `method` `current` - `crates/anvil-cli/src/commands/update/release.rs:27`
- `class` `Asset` - `crates/anvil-cli/src/commands/update/release.rs:40`
- `class` `Release` - `crates/anvil-cli/src/commands/update/release.rs:47`
- `method` `version` - `crates/anvil-cli/src/commands/update/release.rs:54`
- `method` `assets_for` - `crates/anvil-cli/src/commands/update/release.rs:59`
- `function` `current_target` - `crates/anvil-cli/src/commands/update/release.rs:71`
- `function` `archive_name` - `crates/anvil-cli/src/commands/update/release.rs:93`
- `function` `parse_checksum` - `crates/anvil-cli/src/commands/update/release.rs:99`
- `constant` `CHECK_INTERVAL_SECS` - `crates/anvil-cli/src/commands/update/state.rs:14`
- `class` `Installed` - `crates/anvil-cli/src/commands/update/state.rs:18`
- `class` `UpdateState` - `crates/anvil-cli/src/commands/update/state.rs:24`
- `method` `load` - `crates/anvil-cli/src/commands/update/state.rs:45`
- `method` `save` - `crates/anvil-cli/src/commands/update/state.rs:52`
- `method` `check_due` - `crates/anvil-cli/src/commands/update/state.rs:59`
- `function` `now_secs` - `crates/anvil-cli/src/commands/update/state.rs:64`
- `class` `UpdateMode` - `crates/anvil-core/src/config/self_update.rs:8`
- `method` `as_str` - `crates/anvil-core/src/config/self_update.rs:20`
- `class` `UpdateConfig` - `crates/anvil-core/src/config/self_update.rs:44`
- `method` `is_default` - `crates/anvil-core/src/config/self_update.rs:51`
- `constant` `BIN_NAME` - `crates/anvil-core/src/self_update.rs:18`
- `function` `agent` - `crates/anvil-core/src/self_update.rs:21`
- `function` `fetch` - `crates/anvil-core/src/self_update.rs:30`
- `function` `sha256_hex` - `crates/anvil-core/src/self_update.rs:49`
- `function` `verify` - `crates/anvil-core/src/self_update.rs:54`
- `function` `unpack` - `crates/anvil-core/src/self_update.rs:68`
- `function` `replace_exe` - `crates/anvil-core/src/self_update.rs:142`
- `function` `remove_leftovers` - `crates/anvil-core/src/self_update.rs:169`
<!-- anvil:outline:end -->

# Invariants

- A binary is swapped in only after its archive matches the published `.sha256` and the staged copy reports the expected version with `--version`; any failure leaves the installed binary untouched.
- The old binary is renamed aside (`<name>.old-<millis>`) because a running Windows executable cannot be deleted; `remove_leftovers` deletes them at the next session start.
- Development builds (a `debug`/`release`/`deps` folder under a `target` folder) are never replaced; `CI` or `ANVIL_NO_UPDATE` turns the automatic check off.
- At most one background check a day: the session writes `last_check` before it starts the detached `anvil update --background` through `commands/background::spawn_detached` (PowerShell `Start-Process` on Windows so the hook's pipes are not inherited, a new process group elsewhere).
- An update installed in the background is reported once, by the next session, then cleared from the state.

# Dependencies

`ureq` for HTTPS, `sha2` for the digest, `tar` (Windows 10 and later ship bsdtar in System32; Linux and macOS ship one), `user_config::anvil_dir` for the config and state files. `ANVIL_UPDATE_URL` replaces the release API URL.

# Related

- [config](../config/overview.md)
