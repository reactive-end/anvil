---
type: Code Module
title: scripts
description: "Maintenance script that regenerates `docs/anvil-logo.svg` from the Braille banner art of the CLI."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:30.587Z"
sources:
  - id: scripts
    resource: "../../../../scripts/"
    title: scripts/**
    last_modified: "2026-11-28T11:02:35-04:00"
x-anvil-paths:
  - scripts/**
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

The README logo is drawn from the same art as the terminal banner, so it is regenerated from `ui.rs` instead of being edited by hand.

# Responsibilities

- `logo_svg.py`: reads the `ANVIL_ART_LINES` constant of `crates/anvil-cli/src/ui.rs`, turns each Braille cell into dots shaded with the CLI's grey gradient, and writes the SVG (`python scripts/logo_svg.py crates/anvil-cli/src/ui.rs docs/anvil-logo.svg`).
- Not part of the binary or of any check.

# Public interface

<!-- anvil:outline:start -->
- `function` `Get-ReleaseTarget` - `scripts/install.ps1:44`
- `function` `Get-ReleaseBinary` - `scripts/install.ps1:54`
- `function` `usage_error` - `scripts/install.sh:31`
- `function` `detect_target` - `scripts/install.sh:67`
- `function` `latest_tag` - `scripts/install.sh:80`
- `function` `download_asset` - `scripts/install.sh:95`
- `function` `verify_checksum` - `scripts/install.sh:106`
- `function` `install_from_release` - `scripts/install.sh:117`
- `function` `install_from_source` - `scripts/install.sh:142`
- `function` `grey` - `scripts/logo_svg.py:8`
<!-- anvil:outline:end -->

# Invariants

- The SVG follows the banner: change the art in `ui.rs`, then run the script.

# Dependencies

Python 3 standard library only.

# Related

- [ui](../../anvil-cli/ui/overview.md)
