---
type: Code Module
title: diff_grep
description: "13 source files, 40 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:07.845Z"
x-anvil-paths:
  - crates/anvil-core/src/diff_grep/**
  - crates/anvil-core/src/diff_grep.rs
x-anvil-synced-commit: db88ea78dc1b
---
# diff_grep

## Purpose

13 source files, 40 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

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

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
