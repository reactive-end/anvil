import type { Catalog, ModelInfo } from '../types'

const SAFE_ID = /^[A-Za-z0-9._-]+$/

/** An executor on an Antigravity model (`agy:<id>`): its agent is a Haiku relay to `agy`. */
export const isAgyModel = (model: string) => model.startsWith('agy:')

/**
 * `anvil agy models --json` as executor picker rows. The id already carries the effort, so the
 * rows take none; anything malformed is dropped.
 */
export function parseAgyModels(json: string): ModelInfo[] {
  try {
    const rows: unknown = JSON.parse(json)

    if (!Array.isArray(rows)) {
      return []
    }

    return rows.flatMap(row => {
      const { id, label } = (row ?? {}) as { id?: unknown; label?: unknown }

      return typeof id === 'string' && SAFE_ID.test(id) && typeof label === 'string'
        ? [{ id: `agy:${id}`, name: `Antigravity · ${label}`, section: 'overflow' as const, efforts: [] }]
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
