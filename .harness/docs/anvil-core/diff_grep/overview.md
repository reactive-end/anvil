---
type: Code Module
title: diff_grep
description: "Token-bounded, noise-filtered diffs and gitignore-aware repository search (`anvil diff`, `anvil grep`, the MCP `grep` tool), annotated with enclosing symbols."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:18.248Z"
sources:
  - id: diff_grep
    resource: "../../../../crates/anvil-core/src/diff_grep/"
    title: crates/anvil-core/src/diff_grep/**
    last_modified: "2026-11-27T14:34:39-04:00"
  - id: diff_grep.rs
    resource: "../../../../crates/anvil-core/src/diff_grep.rs"
    title: crates/anvil-core/src/diff_grep.rs
    last_modified: "2026-11-27T14:34:39-04:00"
x-anvil-paths:
  - crates/anvil-core/src/diff_grep/**
  - crates/anvil-core/src/diff_grep.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Agents read diffs and search results constantly; these utilities return only what fits a token budget and skip lockfiles, generated files, and other noise.

# Responsibilities

- `diff`: unified diff compression with line and token caps.
- `grep`: search through the built-in engine (`ignore` walker with ripgrep's `grep-regex`/`grep-searcher`) or the optional Microsoft `tgrep` backend, configured in `.harness/config.json`.
- `paths`: which repository paths a search may read; `render` and `compat`: compact grouped text and the flat legacy view.

# Public interface

<!-- anvil:outline:start -->
- `module` `diff` - `crates/anvil-core/src/diff_grep.rs:5`
- `module` `grep` - `crates/anvil-core/src/diff_grep.rs:6`
- `module` `tgrep` - `crates/anvil-core/src/diff_grep.rs:9`
- `function` `is_noise_file` - `crates/anvil-core/src/diff_grep.rs:36`
- `function` `normalize_slashed` - `crates/anvil-core/src/diff_grep.rs:81`
- `function` `run` - `crates/anvil-core/src/diff_grep/builtin.rs:24`
- `class` `FileSink` - `crates/anvil-core/src/diff_grep/builtin/sink.rs:13`
- `method` `new` - `crates/anvil-core/src/diff_grep/builtin/sink.rs:24`
- `method` `into_hits` - `crates/anvil-core/src/diff_grep/builtin/sink.rs:37`
- `function` `clean_line` - `crates/anvil-core/src/diff_grep/builtin/sink.rs:94`
- `constant` `MAX_FILE_BYTES` - `crates/anvil-core/src/diff_grep/builtin/walk.rs:15`
- `class` `Candidate` - `crates/anvil-core/src/diff_grep/builtin/walk.rs:18`
- `function` `collect_files` - `crates/anvil-core/src/diff_grep/builtin/walk.rs:24`
- `class` `CompressedGrep` - `crates/anvil-core/src/diff_grep/compat.rs:16`
- `function` `compressed_grep` - `crates/anvil-core/src/diff_grep/compat.rs:28`
- `class` `CompressedDiff` - `crates/anvil-core/src/diff_grep/diff.rs:10`
- `function` `compress_diff` - `crates/anvil-core/src/diff_grep/diff.rs:22`
- `class` `GrepOptions` - `crates/anvil-core/src/diff_grep/grep.rs:24`
- `method` `new` - `crates/anvil-core/src/diff_grep/grep.rs:55`
- `class` `LineMatch` - `crates/anvil-core/src/diff_grep/grep.rs:76`
- `class` `FileMatches` - `crates/anvil-core/src/diff_grep/grep.rs:87`
- `class` `GrepReport` - `crates/anvil-core/src/diff_grep/grep.rs:95`
- `class` `FileHits` - `crates/anvil-core/src/diff_grep/grep.rs:110`
- `function` `grep` - `crates/anvil-core/src/diff_grep/grep.rs:119`
- `function` `grep_with_backend` - `crates/anvil-core/src/diff_grep/grep.rs:125`
- `function` `grep_with_binary` - `crates/anvil-core/src/diff_grep/grep.rs:134`
- `function` `assemble` - `crates/anvil-core/src/diff_grep/grep.rs:169`
- `constant` `TGREP_EXCLUDE_GLOBS` - `crates/anvil-core/src/diff_grep/paths.rs:14`
- `function` `entry_allowed` - `crates/anvil-core/src/diff_grep/paths.rs:27`
- `function` `is_searchable_path` - `crates/anvil-core/src/diff_grep/paths.rs:35`
- `function` `render` - `crates/anvil-core/src/diff_grep/render.rs:19`
- `function` `find_binary` - `crates/anvil-core/src/diff_grep/tgrep.rs:25`
- `function` `auto_eligible` - `crates/anvil-core/src/diff_grep/tgrep.rs:30`
- `function` `status_shows_fresh_server` - `crates/anvil-core/src/diff_grep/tgrep.rs:50`
- `function` `run` - `crates/anvil-core/src/diff_grep/tgrep.rs:61`
- `function` `build_args` - `crates/anvil-core/src/diff_grep/tgrep.rs:79`
- `function` `build_report` - `crates/anvil-core/src/diff_grep/tgrep.rs:116`
- `class` `ParsedFile` - `crates/anvil-core/src/diff_grep/tgrep_parse.rs:8`
- `class` `ParsedStream` - `crates/anvil-core/src/diff_grep/tgrep_parse.rs:16`
- `function` `parse_json_stream` - `crates/anvil-core/src/diff_grep/tgrep_parse.rs:23`
<!-- anvil:outline:end -->

# Invariants

- Anvil never builds a `.tgrep/` index or starts `tgrep serve`; it only uses what the user already runs.
- Hidden and ignored paths are skipped except the folders that are always searched (`.github/`, `.claude/`, `.agents/`, the docs and rules under `.harness/`).

# Dependencies

`config` (backend choice), `fs_util`, `proc_util`, and `stats`.

# Related

- [compressor](../compressor/overview.md)
- [query](../../anvil-graph/query/overview.md)
