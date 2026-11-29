---
type: Code Module
title: integrations
description: "13 source files, 50 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:03.895Z"
x-anvil-paths:
  - integrations/**
x-anvil-synced-commit: db88ea78dc1b
---
# integrations

## Purpose

13 source files, 50 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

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
- `constant` `STRINGS` - `integrations/claude-code/anvil-mode/hooks/i18n.ts:18`
- `function` `modelName` - `integrations/claude-code/anvil-mode/hooks/i18n.ts:52`
- `function` `effortName` - `integrations/claude-code/anvil-mode/hooks/i18n.ts:60`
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
- `typealias` `WorldOptions` - `integrations/claude-code/anvil-mode/hooks/kit.ts:119`
- `function` `world` - `integrations/claude-code/anvil-mode/hooks/kit.ts:135`
- `function` `mount` - `integrations/claude-code/anvil-mode/hooks/kit.ts:238`
- `typealias` `LangIo` - `integrations/claude-code/anvil-mode/hooks/language.ts:11`
- `function` `detectLang` - `integrations/claude-code/anvil-mode/hooks/language.ts:39`
- `function` `toLang` - `integrations/claude-code/anvil-mode/hooks/locale.ts:4`
- `function` `parseRegLanguages` - `integrations/claude-code/anvil-mode/hooks/locale.ts:19`
- `function` `parseRegLocaleName` - `integrations/claude-code/anvil-mode/hooks/locale.ts:26`
- `function` `parseAppleLanguages` - `integrations/claude-code/anvil-mode/hooks/locale.ts:31`
- `function` `firstLang` - `integrations/claude-code/anvil-mode/hooks/locale.ts:38`
- `typealias` `CatalogIo` - `integrations/claude-code/anvil-mode/hooks/models.ts:6`
- `function` `loadCatalog` - `integrations/claude-code/anvil-mode/hooks/models.ts:18`
- `function` `register` - `integrations/claude-code/anvil-mode/hooks/register.tsx:140`
- `typealias` `Actions` - `integrations/claude-code/anvil-mode/hooks/view.tsx:10`
- `function` `band` - `integrations/claude-code/anvil-mode/hooks/view.tsx:62`
- `typealias` `Effort` - `integrations/claude-code/anvil-mode/types/index.d.ts:1`
- `typealias` `Role` - `integrations/claude-code/anvil-mode/types/index.d.ts:3`
- `typealias` `Mode` - `integrations/claude-code/anvil-mode/types/index.d.ts:5`
- `typealias` `Lang` - `integrations/claude-code/anvil-mode/types/index.d.ts:13`
- `typealias` `EffortOption` - `integrations/claude-code/anvil-mode/types/index.d.ts:15`
- `typealias` `ModelInfo` - `integrations/claude-code/anvil-mode/types/index.d.ts:18`
- `typealias` `Catalog` - `integrations/claude-code/anvil-mode/types/index.d.ts:27`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
