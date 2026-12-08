import type { EngineInterface } from 'claude-code'

import type { Brief, Catalog, Effort, Mode, Safe } from '../types'
import { findModel, levelsOf, resolveModel } from './catalog'
import { effortName, modelName } from './i18n'
import type { Strings } from './i18n'

type Ui = ReturnType<EngineInterface['ui']['resolve']>

export type Actions = {
  safe: (enabled: boolean) => void
  mode: (enabled: boolean) => void
  model: (model: string) => void
  level: (effort: Effort) => void
  brief: (enabled: boolean) => void
}

type Props = {
  ui: Ui
  t: Strings
  catalog: Catalog
  now: Mode
  safe: Safe | null
  brief: Brief | null
  act: Actions
}

/**
 * Monochrome padlocks: the text-presentation selector keeps them out of color emoji. A Button
 * carries only text, so the glyph is the host font's (filled on Windows), never an SVG outline.
 */
export const LOCKED = '\u{1F512}\u{FE0E}'
export const UNLOCKED = '\u{1F513}\u{FE0E}'

/** The padlock, closed while Anvil asks before risky commands; a press flips it. */
function padlock(ui: Ui, safe: Safe, act: Actions) {
  const { Button } = ui

  return (
    <Button
      key="safe-mode"
      plain
      label={safe.enabled ? LOCKED : UNLOCKED}
      onPress={() => act.safe(!safe.enabled)}
    />
  )
}

/** The catalog in order, main then overflow; a current model it lacks is listed too. */
function modelOptions(catalog: Catalog, t: Strings, current: string) {
  const ordered = [
    ...catalog.models.filter(model => model.section === 'main'),
    ...catalog.models.filter(model => model.section === 'overflow'),
  ]
  const options = ordered.map(model => ({ value: model.id, label: model.name }))

  if (findModel(catalog, current) === undefined) {
    options.push({ value: current, label: modelName(current, t) })
  }

  return options
}

/** The executor's model and effort; the orchestrator runs on the session's own picker. */
function executor({ ui, t, catalog, now, act }: Props) {
  const { Box, Select } = ui
  const current = now.executor
  const levels = levelsOf(catalog, current.model).map(level => level.id)
  // A stored level the model does not list stays an option, so the pill is never blank.
  const efforts = levels.includes(current.effort) ? levels : [...levels, current.effort]

  return (
    <Box key="executor" columnGap={1} alignItems="center">
      <Select
        key="executor-model"
        label={t.executorRole}
        value={resolveModel(catalog, current.model)}
        options={modelOptions(catalog, t, resolveModel(catalog, current.model))}
        onSelect={value => act.model(value)}
      />
      {levels.length > 0 && (
        <Select
          key="executor-effort"
          value={current.effort}
          options={efforts.map(id => ({ value: id, label: effortName(id, t) }))}
          onSelect={value => act.level(value as Effort)}
        />
      )}
    </Box>
  )
}

/** How long the agent's replies run: Anvil's brief-replies switch, for this user. */
function replies(ui: Ui, t: Strings, brief: Brief, act: Actions) {
  const { Select } = ui

  return (
    <Select
      key="brief"
      label={t.repliesRole}
      value={brief.enabled ? 'brief' : 'normal'}
      options={[
        { value: 'normal', label: t.repliesNormal },
        { value: 'brief', label: t.repliesBrief },
      ]}
      onSelect={value => act.brief(value === 'brief')}
    />
  )
}

export function band(p: Props) {
  const { Box, Button } = p.ui
  const { t, now, safe, brief, act } = p
  const mode = (
    <Button key="mode" onPress={() => act.mode(!now.enabled)}>
      {now.enabled ? t.turnOff : t.turnOn}
    </Button>
  )
  const first = now.enabled ? executor(p) : mode
  // The padlock hugs what follows it instead of taking the band's wide gap.
  const lead =
    safe?.initialized === true ? (
      <Box key="lead" alignItems="center" columnGap={1}>
        {padlock(p.ui, safe, act)}
        {first}
      </Box>
    ) : (
      first
    )

  // The replies selector and the button that turns the orchestrator off sit at the right edge.
  const right = [
    ...(brief?.initialized === true ? [replies(p.ui, t, brief, act)] : []),
    ...(now.enabled ? [mode] : []),
  ]

  return (
    // Numeric gaps: the named steps are refused by the engine this was tested on.
    <Box
      flexWrap="wrap"
      alignItems="center"
      justifyContent="space-between"
      columnGap={4}
      rowGap={1}
    >
      {lead}
      {right.length > 0 && (
        <Box key="right" alignItems="center" columnGap={4}>
          {right}
        </Box>
      )}
    </Box>
  )
}
