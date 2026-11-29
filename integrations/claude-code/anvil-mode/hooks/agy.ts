import type { Catalog, EffortOption, ModelInfo } from '../types'
import { EFFORTS } from './catalog'

const SAFE_ID = /^[A-Za-z0-9._-]+$/

/** An executor on an Antigravity model (`agy:<id>`): its agent is a Haiku relay to `agy`. */
export const isAgyModel = (model: string) => model.startsWith('agy:')

/** The levels `agy` offers for a family, in the picker's order; unknown ones are dropped. */
const parseLevels = (efforts: unknown): EffortOption[] =>
  Array.isArray(efforts) ? EFFORTS.filter(effort => efforts.includes(effort)).map(id => ({ id })) : []

function familyRow(id: string, label: string, efforts: unknown): ModelInfo {
  const levels = parseLevels(efforts)
  const row: ModelInfo = { id: `agy:${id}`, name: label, section: 'overflow', efforts: levels }

  if (levels.some(level => level.id === 'high')) {
    row.defaultEffort = 'high'
  }

  return row
}

/**
 * `anvil agy models --json` as executor picker rows, one per family with the efforts it offers;
 * anything malformed is dropped.
 */
export function parseAgyModels(json: string): ModelInfo[] {
  try {
    const rows: unknown = JSON.parse(json)

    if (!Array.isArray(rows)) {
      return []
    }

    return rows.flatMap(row => {
      const { id, label, efforts } = (row ?? {}) as { id?: unknown; label?: unknown; efforts?: unknown }

      return typeof id === 'string' && SAFE_ID.test(id) && typeof label === 'string'
        ? [familyRow(id, label, efforts)]
        : []
    })
    // anvil-allow(no-swallowed-errors): output that is not JSON means no usable agy list; the picker then shows only Claude models [T-076]
  } catch {
    return []
  }
}

/** The picker's catalog with the Antigravity models after its own. */
export function withAgy(catalog: Catalog, agy: readonly ModelInfo[]): Catalog {
  const known = new Set(catalog.models.map(model => model.id))

  return { ...catalog, models: [...catalog.models, ...agy.filter(model => !known.has(model.id))] }
}
