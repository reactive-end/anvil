---
type: Code Module
title: anvil-docs
description: "19 source files, 139 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:10.936Z"
x-anvil-paths:
  - crates/anvil-docs/src/**
x-anvil-synced-commit: db88ea78dc1b
---
# anvil-docs

## Purpose

19 source files, 139 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `Bundle` - `crates/anvil-docs/src/bundle.rs:11`
- `method` `index_path` - `crates/anvil-docs/src/bundle.rs:24`
- `method` `log_path` - `crates/anvil-docs/src/bundle.rs:29`
- `method` `repo_rel` - `crates/anvil-docs/src/bundle.rs:34`
- `function` `docs_dir` - `crates/anvil-docs/src/bundle.rs:40`
- `function` `sanitize` - `crates/anvil-docs/src/bundle.rs:45`
- `function` `planned` - `crates/anvil-docs/src/bundle.rs:71`
- `function` `existing` - `crates/anvil-docs/src/bundle.rs:119`
- `function` `has_bundles` - `crates/anvil-docs/src/bundle.rs:146`
- `function` `project_of_doc_path` - `crates/anvil-docs/src/bundle.rs:156`
- `class` `Concept` - `crates/anvil-docs/src/concept.rs:13`
- `method` `key` - `crates/anvil-docs/src/concept.rs:25`
- `method` `full_id` - `crates/anvil-docs/src/concept.rs:31`
- `method` `is_named` - `crates/anvil-docs/src/concept.rs:36`
- `class` `Scan` - `crates/anvil-docs/src/concept.rs:44`
- `function` `find` - `crates/anvil-docs/src/concept.rs:53`
- `function` `markdown_files` - `crates/anvil-docs/src/concept.rs:58`
- `function` `is_reserved` - `crates/anvil-docs/src/concept.rs:79`
- `function` `scan` - `crates/anvil-docs/src/concept.rs:90`
- `function` `scan_all` - `crates/anvil-docs/src/concept.rs:114`
- `class` `NewConcept` - `crates/anvil-docs/src/create.rs:25`
- `function` `normalize_module` - `crates/anvil-docs/src/create.rs:37`
- `function` `init_bundle` - `crates/anvil-docs/src/create.rs:63`
- `function` `append_log` - `crates/anvil-docs/src/create.rs:83`
- `function` `add_to_index` - `crates/anvil-docs/src/create.rs:91`
- `function` `create_concept` - `crates/anvil-docs/src/create.rs:139`
- `class` `Freshness` - `crates/anvil-docs/src/drift.rs:13`
- `method` `is_stale` - `crates/anvil-docs/src/drift.rs:21`
- `method` `reason` - `crates/anvil-docs/src/drift.rs:26`
- `class` `Drift` - `crates/anvil-docs/src/drift.rs:35`
- `method` `new` - `crates/anvil-docs/src/drift.rs:41`
- `method` `check` - `crates/anvil-docs/src/drift.rs:54`
- `function` `digest` - `crates/anvil-docs/src/drift.rs:97`
- `function` `sync_state` - `crates/anvil-docs/src/drift.rs:115`
- `function` `documenting` - `crates/anvil-docs/src/drift.rs:132`
- `class` `FrontmatterError` - `crates/anvil-docs/src/frontmatter.rs:12`
- `class` `Document` - `crates/anvil-docs/src/frontmatter.rs:35`
- `method` `parse` - `crates/anvil-docs/src/frontmatter.rs:80`
- `method` `new` - `crates/anvil-docs/src/frontmatter.rs:103`
- `method` `meta` - `crates/anvil-docs/src/frontmatter.rs:108`
- `method` `meta_mut` - `crates/anvil-docs/src/frontmatter.rs:113`
- `method` `body` - `crates/anvil-docs/src/frontmatter.rs:119`
- `method` `set_body` - `crates/anvil-docs/src/frontmatter.rs:124`
- `method` `render` - `crates/anvil-docs/src/frontmatter.rs:129`
- `function` `read_head` - `crates/anvil-docs/src/frontmatter.rs:142`
- `function` `head_short` - `crates/anvil-docs/src/git.rs:15`
- `function` `commit_exists` - `crates/anvil-docs/src/git.rs:21`
- `function` `changed_since` - `crates/anvil-docs/src/git.rs:30`
- `module` `bundle` - `crates/anvil-docs/src/lib.rs:7`
- `module` `concept` - `crates/anvil-docs/src/lib.rs:8`
- `module` `create` - `crates/anvil-docs/src/lib.rs:9`
- `module` `drift` - `crates/anvil-docs/src/lib.rs:10`
- `module` `frontmatter` - `crates/anvil-docs/src/lib.rs:11`
- `module` `git` - `crates/anvil-docs/src/lib.rs:12`
- `module` `links` - `crates/anvil-docs/src/lib.rs:13`
- `module` `markdown_edit` - `crates/anvil-docs/src/lib.rs:14`
- `module` `meta` - `crates/anvil-docs/src/lib.rs:15`
- `module` `outline` - `crates/anvil-docs/src/lib.rs:16`
- `module` `paths` - `crates/anvil-docs/src/lib.rs:17`
- `module` `refresh` - `crates/anvil-docs/src/lib.rs:18`
- ... and 79 more exported symbols
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
