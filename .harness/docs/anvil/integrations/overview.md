---
type: Code Module
title: integrations
description: "Source of the `anvil-mode` Claude Code mod: the status band above the prompt, its model catalog, Antigravity models, and locale handling, in TypeScript."
status: draft
generated:
  by: anvil/0.13.0
  at: "2026-12-08T14:55:20.795Z"
sources:
  - id: integrations
    resource: "../../../../integrations/"
    title: integrations/**
    last_modified: "2026-12-08T10:55:19-04:00"
x-anvil-paths:
  - integrations/**
x-anvil-synced-commit: 8b8bf6117145
---

# Purpose

Claude Code mods are TypeScript hooks; this folder holds the ones Anvil ships as the `anvil-mode` plugin, so the band that shows Anvil's state and switches (orchestrator, models, safe mode, brief replies) lives next to the Rust code that embeds and serves it.

# Responsibilities

- `hooks/register.tsx`: registers the hooks and the `/anvil-mode`, `/anvil-safe` and `/anvil-brief` commands, and mirrors `anvil orchestrator|safe-mode|brief status --json` into the mod's state.
- `hooks/view.tsx`: the band (`AbovePrompt`): the safe-mode padlock, the orchestrator switch or the executor's model and effort, and, at the right edge (`justifyContent: space-between`), the Replies selector (Normal / Brief) followed by the button that turns orchestrator mode off.
- `hooks/kit.ts`: the test world the `*.test.tsx` files mount (a fake `anvil` CLI, catalog and OS probes); development only, never embedded.
- `hooks/catalog.ts`, `models.ts`, `agy.ts`: the models offered for the orchestrator/executor pair, including Antigravity (`agy`) executors.
- `hooks/i18n.ts`, `locale.ts`, `language.ts`: the band's texts in the user's language (`locale.test.ts` covers it).
- `types/index.d.ts`: the types of the mod API the hooks use.
- Not responsible for installing the mod: `anvil-adapters` embeds these files in the binary and writes them to the Anvil-owned plugin folder.

# Public interface

<!-- anvil:outline:start -->
- `function` `isAgyModel` - `integrations/claude-code/anvil-mode/hooks/agy.ts:7`
- `function` `parseAgyModels` - `integrations/claude-code/anvil-mode/hooks/agy.ts:28`
- `function` `withAgy` - `integrations/claude-code/anvil-mode/hooks/agy.ts:50`
- `constant` `EFFORTS` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:3`
- `constant` `ALIASES` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:4`
- `function` `parseCatalog` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:62`
- `function` `newestCatalog` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:108`
- `constant` `FALLBACK` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:125`
- `function` `resolveModel` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:135`
- `function` `findModel` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:137`
- `function` `levelsOf` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:144`
- `function` `fitEffort` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:151`
- `function` `setupFor` - `integrations/claude-code/anvil-mode/hooks/catalog.ts:171`
- `typealias` `Strings` - `integrations/claude-code/anvil-mode/hooks/i18n.ts:3`
- `constant` `STRINGS` - `integrations/claude-code/anvil-mode/hooks/i18n.ts:27`
- `function` `modelName` - `integrations/claude-code/anvil-mode/hooks/i18n.ts:79`
- `function` `effortName` - `integrations/claude-code/anvil-mode/hooks/i18n.ts:87`
- `typealias` `Engine` - `integrations/claude-code/anvil-mode/hooks/kit.ts:4`
- `typealias` `On` - `integrations/claude-code/anvil-mode/hooks/kit.ts:5`
- `constant` `BAND` - `integrations/claude-code/anvil-mode/hooks/kit.ts:7`
- `constant` `PROMPT` - `integrations/claude-code/anvil-mode/hooks/kit.ts:22`
- `constant` `START` - `integrations/claude-code/anvil-mode/hooks/kit.ts:24`
- `constant` `REG_LANGUAGES` - `integrations/claude-code/anvil-mode/hooks/kit.ts:26`
- `function` `catalogFile` - `integrations/claude-code/anvil-mode/hooks/kit.ts:41`
- `function` `status` - `integrations/claude-code/anvil-mode/hooks/kit.ts:83`
- `function` `ran` - `integrations/claude-code/anvil-mode/hooks/kit.ts:96`
- `function` `settled` - `integrations/claude-code/anvil-mode/hooks/kit.ts:103`
- `typealias` `World` - `integrations/claude-code/anvil-mode/hooks/kit.ts:109`
- `typealias` `WorldOptions` - `integrations/claude-code/anvil-mode/hooks/kit.ts:125`
- `function` `world` - `integrations/claude-code/anvil-mode/hooks/kit.ts:185`
- `function` `mount` - `integrations/claude-code/anvil-mode/hooks/kit.ts:299`
- `typealias` `LangIo` - `integrations/claude-code/anvil-mode/hooks/language.ts:11`
- `function` `detectLang` - `integrations/claude-code/anvil-mode/hooks/language.ts:39`
- `function` `toLang` - `integrations/claude-code/anvil-mode/hooks/locale.ts:4`
- `function` `parseRegLanguages` - `integrations/claude-code/anvil-mode/hooks/locale.ts:19`
- `function` `parseRegLocaleName` - `integrations/claude-code/anvil-mode/hooks/locale.ts:26`
- `function` `parseAppleLanguages` - `integrations/claude-code/anvil-mode/hooks/locale.ts:31`
- `function` `firstLang` - `integrations/claude-code/anvil-mode/hooks/locale.ts:38`
- `typealias` `CatalogIo` - `integrations/claude-code/anvil-mode/hooks/models.ts:6`
- `function` `loadCatalog` - `integrations/claude-code/anvil-mode/hooks/models.ts:18`
- `function` `register` - `integrations/claude-code/anvil-mode/hooks/register.tsx:201`
- `typealias` `Actions` - `integrations/claude-code/anvil-mode/hooks/view.tsx:10`
- `constant` `LOCKED` - `integrations/claude-code/anvil-mode/hooks/view.tsx:32`
- `constant` `UNLOCKED` - `integrations/claude-code/anvil-mode/hooks/view.tsx:33`
- `function` `band` - `integrations/claude-code/anvil-mode/hooks/view.tsx:111`
- `typealias` `Effort` - `integrations/claude-code/anvil-mode/types/index.d.ts:1`
- `typealias` `Role` - `integrations/claude-code/anvil-mode/types/index.d.ts:3`
- `typealias` `Mode` - `integrations/claude-code/anvil-mode/types/index.d.ts:5`
- `typealias` `Safe` - `integrations/claude-code/anvil-mode/types/index.d.ts:13`
- `typealias` `Brief` - `integrations/claude-code/anvil-mode/types/index.d.ts:16`
- `typealias` `Lang` - `integrations/claude-code/anvil-mode/types/index.d.ts:19`
- `typealias` `EffortOption` - `integrations/claude-code/anvil-mode/types/index.d.ts:21`
- `typealias` `ModelInfo` - `integrations/claude-code/anvil-mode/types/index.d.ts:24`
- `typealias` `Catalog` - `integrations/claude-code/anvil-mode/types/index.d.ts:33`
<!-- anvil:outline:end -->

# Invariants

- The files here are what the binary embeds (`include_str!` in `anvil-adapters`), so a change only reaches users with a new build.

# Dependencies

The Claude Code mod API (types in `types/`); embedded by [claude_code](../../anvil-adapters/claude_code/overview.md).

# Related

- [claude_code](../../anvil-adapters/claude_code/overview.md)
