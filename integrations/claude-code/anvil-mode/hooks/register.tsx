import { atom, read, update } from 'claude-code'
import type { EngineInterface, Register } from 'claude-code'

import type { Brief, Effort, Mode, Safe } from '../types'
import { isAgyModel, parseAgyModels, withAgy } from './agy'
import { FALLBACK, setupFor } from './catalog'
import { STRINGS } from './i18n'
import type { Strings } from './i18n'
import { detectLang } from './language'
import { loadCatalog } from './models'
import { band } from './view'
import type { Actions } from './view'

const mode = atom({ plugin: 'anvil-mode', key: 'mode' } as const, null, {
  shape: 'mode-1',
})
const safe = atom({ plugin: 'anvil-mode', key: 'safe' } as const, null, { shape: 'safe-1' })
const brief = atom({ plugin: 'anvil-mode', key: 'brief' } as const, null, { shape: 'brief-1' })
const lang = atom({ plugin: 'anvil-mode', key: 'lang' } as const, null)
const catalog = atom({ plugin: 'anvil-mode', key: 'catalog' } as const, null, {
  shape: 'catalog-1',
})
const agy = atom({ plugin: 'anvil-mode', key: 'agy' } as const, null, { shape: 'agy-2' })

/** A shell command that switches safe mode: the agent's, once the user allowed it. */
const SWITCHES_SAFE_MODE = /\bsafe-mode\s+(on|off)\b/

/** A shell command that switches brief replies: the agent's, when the person asked for it. */
const SWITCHES_BRIEF = /\bbrief\s+(on|off)\b/

/** The language is detected detached; English until it lands. */
const strings = async ($: EngineInterface) => STRINGS[(await read($, lang)) ?? 'en']

let loading: Promise<void> | null = null

/** Starts a catalog load unless one runs; nobody waits on it, a failure keeps the last list. */
function reloadCatalog($: EngineInterface) {
  loading ??= loadCatalog({
    env: {
      CLAUDE_CONFIG_DIR: () => $.env.get('CLAUDE_CONFIG_DIR'),
      USERPROFILE: () => $.env.get('USERPROFILE'),
      HOME: () => $.env.get('HOME'),
    },
    list: dir => $.fs.list(dir),
    read: path => $.fs.read(path),
  })
    .then(async found => {
      if (found !== null) {
        await update($, catalog, () => found)
      }
    })
    .catch(() => undefined)
    .finally(() => {
      loading = null
    })
}

/**
 * The Antigravity models, once per session (Anvil caches them for a day). Detached; without `agy`
 * the list stays empty.
 */
function loadAgy($: EngineInterface) {
  void (async () => {
    const root = await $.session.root()
    const listed = await $.process.run(['anvil', '--root', root, 'agy', 'models', '--json'], {
      cwd: root,
      timeoutMs: 70_000,
    })
    const found = listed.exitCode === 0 ? parseAgyModels(listed.stdout) : []
    await update($, agy, () => found)
  })().catch(() => undefined)
}

/** Detects the language, then re-registers the command in it. Never throws. */
async function localize($: EngineInterface) {
  try {
    const detected = await detectLang({
      sysname: async () => (await $.session.machine()).sysname,
      run: async argv => {
        const ran = await $.process.run(argv, { timeoutMs: 1500 })

        return ran.exitCode === 0 ? ran.stdout : ''
      },
      env: {
        LC_ALL: () => $.env.get('LC_ALL'),
        LC_MESSAGES: () => $.env.get('LC_MESSAGES'),
        LANG: () => $.env.get('LANG'),
      },
    })
    await update($, lang, () => detected)

    if (detected !== 'en') {
      await registerCommands($, STRINGS[detected])
    }
  } catch {
    // the band stays in English
  }
}

async function registerCommands($: EngineInterface, t: Strings) {
  await $.command.register({ name: 'anvil-mode', description: t.commandDescription })
  await $.command.register({ name: 'anvil-safe', description: t.safeCommandDescription })
  await $.command.register({ name: 'anvil-brief', description: t.briefCommandDescription })
}

async function anvil($: EngineInterface, args: readonly string[]) {
  const root = await $.session.root()

  return $.process.run(['anvil', '--root', root, ...args], { cwd: root, timeoutMs: 10_000 })
}

/** What `anvil <noun> status --json` prints, or `null` when Anvil cannot say. */
async function status<T>($: EngineInterface, noun: string): Promise<T | null> {
  try {
    const ran = await anvil($, [noun, 'status', '--json'])

    return ran.exitCode === 0 ? (JSON.parse(ran.stdout) as T) : null
  } catch {
    return null
  }
}

/** Runs a change; a failure is a toast, never a throw. */
async function change($: EngineInterface, args: readonly string[]) {
  try {
    const ran = await anvil($, args)

    if (ran.exitCode !== 0) {
      const t = await strings($)
      $.ui.toast(t.failed(ran.stderr.trim() || t.noChange))
    }
  } catch {
    $.ui.toast((await strings($)).unavailable)
  }
}

/** Anvil owns the mode; the mod only mirrors what `status` reports. */
async function refresh($: EngineInterface): Promise<Mode | null> {
  const next = await status<Mode>($, 'orchestrator')
  await update($, mode, () => next)

  return next
}

/** Safe mode is Anvil's too: the padlock mirrors `safe-mode status`. */
async function refreshSafe($: EngineInterface): Promise<Safe | null> {
  const next = await status<Safe>($, 'safe-mode')
  await update($, safe, () => next)

  return next
}

async function apply($: EngineInterface, args: readonly string[]) {
  await change($, ['orchestrator', ...args])
  await refresh($)
}

/** Shows the padlock's new state at once, then lets Anvil confirm or correct it. */
async function lock($: EngineInterface, enabled: boolean): Promise<Safe | null> {
  await update($, safe, now => (now === null ? null : { ...now, enabled }))
  await change($, ['safe-mode', enabled ? 'on' : 'off'])

  return refreshSafe($)
}

/** Brief replies belong to Anvil too: the selector mirrors `brief status`. */
async function refreshBrief($: EngineInterface): Promise<Brief | null> {
  const next = await status<Brief>($, 'brief')
  await update($, brief, () => next)

  return next
}

/** Shows the selector's new value at once, then lets Anvil confirm or correct it. */
async function shorten($: EngineInterface, enabled: boolean): Promise<Brief | null> {
  await update($, brief, now => (now === null ? null : { ...now, enabled }))
  await change($, ['brief', enabled ? 'on' : 'off'])

  return refreshBrief($)
}

/** After a shell command that switched safe mode or brief replies, the band shows the new state. */
async function follow<R>($: EngineInterface, command: string, ran: R): Promise<R> {
  if (SWITCHES_SAFE_MODE.test(command)) {
    await refreshSafe($)
  }

  if (SWITCHES_BRIEF.test(command)) {
    await refreshBrief($)
  }

  return ran
}

/** Shows the pick at once, then lets Anvil confirm or correct it. */
async function pick($: EngineInterface, next: Mode, args: readonly string[]) {
  await update($, mode, () => next)
  await apply($, args)
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await registerCommands($, STRINGS.en)
    void localize($)
    reloadCatalog($)
    loadAgy($)
    void refresh($)
    void refreshSafe($)
    void refreshBrief($)

    return next(e)
  })

  on('command.run', { command: 'anvil-mode' }, async $ => {
    const t = await strings($)
    const now = await refresh($)

    if (!now?.initialized) {
      return { text: t.notInitialized }
    }

    await apply($, [now.enabled ? 'off' : 'on'])

    return { text: now.enabled ? t.modeOff : t.modeOn }
  })

  on('command.run', { command: 'anvil-safe' }, async $ => {
    const t = await strings($)
    const now = await refreshSafe($)

    if (!now?.initialized) {
      return { text: t.notInitialized }
    }

    const after = await lock($, !now.enabled)

    if (after === null || after.enabled === now.enabled) {
      return { text: t.failed(t.noChange) }
    }

    return { text: after.enabled ? t.safeOn : t.safeOff }
  })

  on('command.run', { command: 'anvil-brief' }, async $ => {
    const t = await strings($)
    const now = await refreshBrief($)

    if (!now?.initialized) {
      return { text: t.notInitialized }
    }

    const after = await shorten($, !now.enabled)

    if (after === null || after.enabled === now.enabled) {
      return { text: t.failed(t.noChange) }
    }

    return { text: after.enabled ? t.briefOn : t.briefOff }
  })

  on('prompt.submit', async ($, e, next) => {
    reloadCatalog($)
    await Promise.all([refresh($), refreshSafe($), refreshBrief($)])

    return next(e)
  })

  // Observers only: a failure replays the call's own result, never runs it twice.
  on('tool.call', { tool: 'Bash' }, async ($, e, next) =>
    follow($, e.command, await next(e)),
  ).catch(($, e, next) => next(e))
  on('tool.call', { tool: 'PowerShell' }, async ($, e, next) =>
    follow($, e.command, await next(e)),
  ).catch(($, e, next) => next(e))

  on('agent.spawn', async ($, e, next) => {
    const now = await read($, mode)
    const isExecutor = e.subagentType.split(':').pop() === 'anvil-executor'

    // An agy executor's agent runs on Haiku and relays to agy: its own frontmatter decides.
    const model = now?.executor.model ?? 'inherit'

    return now?.enabled && isExecutor && model !== 'inherit' && !isAgyModel(model)
      ? next({ ...e, model })
      : next(e)
  })

  on('ui.render', { component: 'AbovePrompt' }, async ($, e, next) => {
    const now = await read($, mode)

    if (e.props.hasSurvey || !now?.initialized) {
      return next(e)
    }

    // Neither of these waits on detection or on the catalog: they redraw when they land.
    const t = await strings($)
    const known = withAgy((await read($, catalog)) ?? FALLBACK, (await read($, agy)) ?? [])
    const setup = (what: { model?: string; effort?: Effort }) => {
      const made = setupFor(known, now, what)
      void pick($, made.next, made.args)
    }
    const act: Actions = {
      safe: enabled => void lock($, enabled),
      mode: enabled => void pick($, { ...now, enabled }, [enabled ? 'on' : 'off']),
      model: model => setup({ model }),
      level: effort => setup({ effort }),
      brief: enabled => void shorten($, enabled),
    }

    return band({
      ui: $.ui.resolve(e),
      t,
      catalog: known,
      now,
      safe: await read($, safe),
      brief: await read($, brief),
      act,
    })
  })
}
