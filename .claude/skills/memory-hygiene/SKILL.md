---
name: memory-hygiene
description: What belongs in Anvil memory, how to read it cheaply (mem_search -> mem_timeline -> mem_get), and how to keep records true.
---

# Memory Hygiene & Progressive Disclosure

`anvil-memory` is a local full-text index over Git-tracked chunks (`.harness/memory/chunks/`), so what you save reaches the whole team, and what is wrong in it misleads the whole team.

## 0. The Protocol: Read Before You Work, Save After

Anvil hands you memory without being asked; act on it:
- **Session start** lists recent records as `[kind] title (key)`. Open the ones that touch your task with `mem_get <key>` before you plan.
- **Before a task** (the `Analyze` step), `mem_search` the area you are about to change for decisions and gotchas.
- **Opening a file** adds the records linked to it (`Memory linked to <file>: ...`), once per session. Read them before you edit that file.
- **Each prompt** gets the memories that match it (prompt assist `memory` mode).
- **Closing a task** (`task_done`) saves a `session` work record, `session:task:<id>@<author>` (tasks are local to each clone, so the key names who closed it; `session:task:<id>` when `share.tasks` is set): what was done, the evidence, and the files touched. It is automatic, so a `mem_save` of the same would be a duplicate.
- **Lessons are yours to save**, and selectively: a decision and its reason, a non-obvious root cause, a constraint, or a domain rule that would be costly to rediscover. Leave out routine progress, speculation and secrets: they bury the records worth finding. Search the `topic_key` first and update that record rather than creating a near-duplicate.

## 0.1 Repository or Global Scope

Memory has two scopes, and every read (`mem_search`, `mem_get`, `mem_timeline`, `mem_context`, session start, prompts) covers both; global hits are marked `scope: global`.
- **Repository** (default): knowledge about this codebase, shared with the team through `.harness/memory/chunks/`.
- **Global** (`mem_save` with `scope: "global"`, `anvil mem save --global`): facts about this machine or this person that every repository needs, stored in `~/.anvil/memory` and never committed. Save one whenever you install or configure something machine-wide (a CLI, an MCP server such as MCP Toolbox for Databases, a runtime version and where it lives), and for the user's working preferences. Before installing a tool, `mem_search` for it: another repository's session may have set it up already.

## 1. Progressive Disclosure (Read Path)

Load memory in three steps, each only as far as you need, instead of dumping records into the context:
1. `mem_search(query, kind?, limit?)` — Returns compact hits (title, `topic_key`, `kind`, date, freshness state) for a few tokens.
2. `mem_timeline(id | topic_key)` — Fetches compact chronological neighborhood only if evolution history matters.
3. `mem_get(id)` — Loads the full observation body **only** for hits you actively need.

If an observation is marked `needs_verification` or `stale` (flagged automatically via `anvil-graph` when linked files/symbols change), verify the current code before trusting it.

## 2. What Goes Where

| Content | Where it lives | Not in |
| :--- | :--- | :--- |
| Code structure, symbols, imports, JSX props, call paths | **`anvil-graph`** (`graph_*`) | `anvil-memory` |
| Repetitive coding mistakes & prohibitions | **`anvil ratchet`** (`.harness/rules/`) | `anvil-memory` |
| **Why** decisions were made (ADRs), env/lib **gotchas**, **domain** rules, **session** continuity | **`anvil-memory`** (`mem_save`) | Prosaic `AGENTS.md` / `CLAUDE.md` |

`kind` is one of `decision`, `gotcha`, `domain` or `session` (which expires).

## 3. `topic_key` Upserts & Privacy

- Pass a stable `topic_key` (e.g., `auth/jwt-refresh-race`, `build/expo-metro-cache`) to `mem_save` so evolving knowledge updates the existing record cleanly instead of creating duplicates.
- Link `related_files` / `related_symbols`, and quote the line the memory rests on (`quotes`): that is how Anvil notices when it stops being true.
- Wrap sensitive snippets in `<private>...</private>`; secrets/tokens are automatically redacted before persistence.

## 4. Review What Is Already There

A record that stopped being true misleads every session that reads it. `anvil mem review` lists the ones whose files were committed to since they were saved, whose quotes or links broke, that may say the same as another, or that are linked to nothing. Run it when the user asks to clean the memory, or after a change that moved many files. It changes nothing; for each record listed:

1. Read it (`mem_get`) and the code it is about.
2. Still true: save it again under its `topic_key`, now with a `quotes` line, so the next review can skip it.
3. No longer true: correct it, or `anvil mem forget <key> --reason "<why>"`. Two that say the same: merge them into one key and forget the other.

Forgetting reaches the whole team, so tell the user which records you removed and why.
