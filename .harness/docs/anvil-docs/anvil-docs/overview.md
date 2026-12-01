---
type: Code Module
title: anvil-docs
description: "Living project documentation as OKF v0.3 bundles in the format of the OKF reference tooling, kept in sync with the code."
status: draft
generated:
  by: anvil/0.12.0
  at: "2026-12-01T16:01:58.696Z"
sources:
  - id: src
    resource: "../../../../crates/anvil-docs/src/"
    title: crates/anvil-docs/src/**
    last_modified: "2026-12-01T09:38:18-04:00"
x-anvil-paths:
  - crates/anvil-docs/src/**
x-anvil-synced-commit: 269316711d86
x-anvil-synced-digest: 0f5855d6e2c749d7
---

# Purpose

Keeps each project's documentation next to its code as an Open Knowledge Format bundle under `.harness/docs/<project>/`, written the way the OKF reference tooling writes it, so `okf_validate.py` and `okf_index.py` accept Anvil's bundles unchanged. It also tells when a concept drifted from the code it documents.

# Responsibilities

- `bundle`, `concept`, `frontmatter`, `yaml`, `meta`: discover bundles, read concepts, and edit frontmatter without re-serialising keys nobody changed.
- `create`, `scaffold`, `refresh`: write concepts (top-level `# Purpose` ... `# Related` sections, title only in the frontmatter), restamp `generated` and the synced commit, log each change.
- `index`: regenerates every `index.md` like `okf_index.py` (`# <type>` and `# Subdirectories` sections, `* [title](link) - description`, sorted by title; the root keeps its frontmatter); `outdated` is its dry run.
- `markdown_edit`: `log.md` entries `* **<Kind>**: <message>` under `## YYYY-MM-DD`, newest first, once a day.
- `sources`: one `sources` entry per `x-anvil-paths` glob (static prefix, path relative to the concept, git's last change date).
- `upgrade`: brings a bundle an earlier Anvil wrote to this format (`anvil docs upgrade`).
- `lang`: the docs language (`docs.language` of the repository, else the user's default, else English) and every text Anvil writes in it: section headings, hints, default descriptions, outline notes, log messages.
- `validate`, `drift`, `trust`, `search`, `links`, `outline`: checks, staleness, trust tiers, BM25 search, link resolution, the generated outline block.
- Not responsible for deciding what a concept says: agents write the prose, people verify it.

# Public interface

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
- `class` `NewConcept` - `crates/anvil-docs/src/create.rs:24`
- `function` `normalize_module` - `crates/anvil-docs/src/create.rs:36`
- `function` `init_bundle` - `crates/anvil-docs/src/create.rs:62`
- `function` `append_log` - `crates/anvil-docs/src/create.rs:79`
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
- `function` `last_commit_date` - `crates/anvil-docs/src/git.rs:52`
- `function` `reindex` - `crates/anvil-docs/src/index.rs:159`
- `function` `outdated` - `crates/anvil-docs/src/index.rs:164`
- `class` `LanguageSource` - `crates/anvil-docs/src/lang.rs:15`
- `function` `resolve` - `crates/anvil-docs/src/lang.rs:22`
- `function` `for_repo` - `crates/anvil-docs/src/lang.rs:33`
- `function` `for_bundle` - `crates/anvil-docs/src/lang.rs:38`
- `function` `sections` - `crates/anvil-docs/src/lang.rs:45`
- `function` `hints` - `crates/anvil-docs/src/lang.rs:68`
- `function` `no_graph_hint` - `crates/anvil-docs/src/lang.rs:88`
- `function` `no_symbols` - `crates/anvil-docs/src/lang.rs:100`
- `function` `more_symbols` - `crates/anvil-docs/src/lang.rs:125`
- `function` `overview_of` - `crates/anvil-docs/src/lang.rs:134`
- ... and 111 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- Every write leaves the bundle's indexes current: `create`, `refresh`, and `upgrade` end with `index::reindex`; a CRLF checkout of the same text counts as current.
- `sources` only grows: derived entries are matched by `resource`, updated in place (`last_modified`), never removed; other entries are kept.
- `upgrade` is idempotent and only rewrites what an earlier Anvil wrote by default (the root `title`/`description`, its log bullets, bodies with `# <title>` then `## Purpose`).
- The body outside the outline markers is never touched by `refresh`; `verify` records a human only.
- OKF's machine tokens stay English in every docs language: frontmatter keys, `status`, `type`, `index.md`/`log.md`, the bold log kinds, `# Subdirectories`.

# Dependencies

`anvil-core` (config, `atomic_write`, git status), `anvil-graph` (the outline and scaffold plans), `git` on the PATH (synced commit, `last_modified`), `yaml-rust2`.

# Related

- OKF v0.3: <https://github.com/open-knowledge-format/open-knowledge-format>
