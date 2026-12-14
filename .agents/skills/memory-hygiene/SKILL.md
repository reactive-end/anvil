---
name: memory-hygiene
description: Progressive disclosure memory workflow (mem_search -> mem_timeline -> mem_get), topic_key upserts, and strict boundaries vs anvil-graph and anvil ratchet.
---

# Memory Hygiene & Progressive Disclosure

`anvil-memory` provides local SQLite FTS5 + conflict-free Git chunks (`.harness/memory/chunks/`). Use it with strict discipline to minimize token usage and prevent stale prose.

## 0. The Protocol: Read Before You Work, Save After

Anvil hands you memory without being asked; act on it:
- **Session start** lists recent records as `[kind] title (key)`. Open the ones that touch your task with `mem_get <key>` before you plan.
- **Before a task** (the `Analyze` step), `mem_search` the area you are about to change for decisions and gotchas.
- **Opening a file** adds the records linked to it (`Memory linked to <file>: ...`), once per session. Read them before you edit that file.
- **Each prompt** gets the memories that match it (prompt assist `memory` mode).
- **Closing a task** (`task_done`) saves a `session` work record, `session:task:<id>@<author>` (tasks are local to each clone, so the key names who closed it; `session:task:<id>` when `share.tasks` is set): what was done, the evidence, and the files touched. It is automatic, so never duplicate it with `mem_save`.
- **Lessons are yours to save**, and selectively: a decision and its reason, a non-obvious root cause, a constraint, or a domain rule that would be costly to rediscover. Never save routine progress, speculation, or secrets. Search the `topic_key` first and update that record rather than creating a near-duplicate.

## 0.1 Repository or Global Scope

Memory has two scopes, and every read (`mem_search`, `mem_get`, `mem_timeline`, `mem_context`, session start, prompts) covers both; global hits are marked `scope: global`.
- **Repository** (default): knowledge about this codebase, shared with the team through `.harness/memory/chunks/`.
- **Global** (`mem_save` with `scope: "global"`, `anvil mem save --global`): facts about this machine or this person that every repository needs, stored in `~/.anvil/memory` and never committed. Save one whenever you install or configure something machine-wide (a CLI, an MCP server such as MCP Toolbox for Databases, a runtime version and where it lives), and for the user's working preferences. Before installing a tool, `mem_search` for it: another repository's session may have set it up already.

## 1. Progressive Disclosure (Read Path)

Always load memory in three cheap steps — **never** bulk-dump memories into context:
1. `mem_search(query, kind?, limit?)` — Returns compact hits (title, `topic_key`, `kind`, date, freshness state) for a few tokens.
2. `mem_timeline(id | topic_key)` — Fetches compact chronological neighborhood only if evolution history matters.
3. `mem_get(id)` — Loads the full observation body **only** for hits you actively need.

If an observation is marked `needs_verification` or `stale` (flagged automatically via `anvil-graph` when linked files/symbols change), verify the current code before trusting it.

## 2. Strict Boundary (What Goes Where)

| Content | Correct System | Never Put In |
| :--- | :--- | :--- |
| Code structure, symbols, imports, JSX props, call paths | **`anvil-graph`** (`graph_*`) | `anvil-memory` |
| Repetitive coding mistakes & prohibitions | **`anvil ratchet`** (`.harness/rules/`) | `anvil-memory` |
| **Why** decisions were made (ADRs), env/lib **gotchas**, **domain** rules, **session** continuity | **`anvil-memory`** (`mem_save`) | Prosaic `AGENTS.md` / `CLAUDE.md` |

Valid `kind` values ONLY: `decision` | `gotcha` | `domain` | `session` (TTL-decayed).

## 3. `topic_key` Upserts & Privacy

- Pass a stable `topic_key` (e.g., `auth/jwt-refresh-race`, `build/expo-metro-cache`) to `mem_save` so evolving knowledge updates the existing record cleanly instead of creating duplicates.
- Always link `related_files` / `related_symbols` so `anvil-graph` can flag staleness automatically.
- Wrap sensitive snippets in `<private>...</private>`; secrets/tokens are automatically redacted before persistence.
