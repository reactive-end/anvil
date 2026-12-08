import { expect, test } from 'claude-code/testing'

import { BAND, REG_LANGUAGES, mount, settled } from './kit'
import type { World } from './kit'
import { LOCKED, UNLOCKED } from './view'

type Ui = Awaited<ReturnType<typeof mount>>['ui']

const padlock = async (ui: Ui) => (await ui.find({ key: 'safe-mode' }))?.text

type Node = { props?: { key?: string }; children?: Node[] }

/** The keys of the band's row, left to right; the left and right groups are listed as their own keys. */
async function row(ui: Ui) {
  const box = await ui.find({ type: 'Box' })

  return ((box?.children ?? []) as Node[]).flatMap(child =>
    child.props?.key === 'lead' || child.props?.key === 'right'
      ? [(child.children ?? []).map(inner => inner.props?.key)]
      : [child.props?.key],
  )
}

test('the padlock leads the band, closed while Anvil asks, and each press flips it', async ($, on) => {
  const { state, ui } = await mount($, on, { registry: REG_LANGUAGES })
  expect(await row(ui)).toEqual([['safe-mode', 'mode'], ['brief']])
  expect(await padlock(ui)).toBe(LOCKED)

  await ui.press({ key: 'safe-mode' })
  await settled(async () => state.calls.includes('safe-mode off'))
  expect(state.safe).toBe(false)
  expect(await padlock(ui)).toBe(UNLOCKED)

  await ui.press({ key: 'safe-mode' })
  await settled(async () => state.calls.includes('safe-mode on'))
  expect(state.safe).toBe(true)
  expect(await padlock(ui)).toBe(LOCKED)
  await ui.unmount()
})

test('with orchestrator mode on the padlock still sits at the left edge', async ($, on) => {
  const { ui } = await mount($, on, { enabled: true, safe: false })
  expect(await row(ui)).toEqual([['safe-mode', 'executor'], ['brief', 'mode']])
  expect(await padlock(ui)).toBe(UNLOCKED)
  await ui.unmount()
})

test('the padlock is drawn on the terminal too', async ($, on) => {
  await mount($, on)
  const terminal = await $.ui.mount({ ...BAND, surface: 'terminal', requestId: 'terminal' })
  expect((await terminal.find({ key: 'safe-mode' }))?.text).toBe(LOCKED)
  await terminal.unmount()
})

test('a refused switch shows the toast and the true state', async ($, on) => {
  const { state, ui } = await mount($, on, { registry: REG_LANGUAGES })
  state.failSafe = true
  await ui.press({ key: 'safe-mode' })
  await settled(async () => state.toasts.length > 0)
  expect(state.toasts).toEqual(['Anvil: denied'])
  await settled(async () => (await padlock(ui)) === LOCKED)
  expect(await padlock(ui)).toBe(LOCKED)
  await ui.unmount()
})

test('an anvil without safe mode draws no padlock and the rest as before', async ($, on) => {
  const { ui } = await mount($, on, { isSafeModeMissing: true })
  expect(await ui.find({ key: 'safe-mode' })).toBeUndefined()
  expect(await row(ui)).toEqual(['mode', ['brief']])
  await ui.unmount()
})

test('/anvil-safe flips safe mode and says what it is now', async ($, on) => {
  const { state } = await mount($, on, { registry: REG_LANGUAGES })
  expect((await $.command.run({ command: 'anvil-safe' })).text).toBe(
    'Modo seguro desactivado: Anvil trabaja sin preguntar.',
  )
  expect(state.safe).toBe(false)
  expect((await $.command.run({ command: 'anvil-safe' })).text).toBe(
    'Modo seguro activado: Anvil pregunta antes de comandos riesgosos.',
  )
  expect(state.safe).toBe(true)

  state.failSafe = true
  expect((await $.command.run({ command: 'anvil-safe' })).text).toBe('Anvil: el cambio falló')
  expect(state.safe).toBe(true)
})

test('the padlock follows the agent switching safe mode from the shell', async ($, on) => {
  const shell: { world?: World } = {}
  on('tool.call', (_, e) => {
    // The agent's command ran (the user allowed it): Anvil now reports safe mode off.
    if (shell.world && e.tool === 'Bash' && e.command.includes('safe-mode off')) {
      shell.world.safe = false
    }

    return { result: { stdout: '', stderr: '', interrupted: false } }
  })
  const { state } = await mount($, on)
  shell.world = state

  const before = state.calls.length
  await $.tool.call({ tool: 'Bash', command: 'git status' })
  expect(state.calls.slice(before)).toEqual([])
  await $.tool.call({ tool: 'Bash', command: 'anvil --root . safe-mode off' })
  expect(state.calls.slice(before)).toEqual(['safe-mode status --json'])

  const again = await $.ui.mount({ ...BAND, surface: 'desktop', requestId: 'again' })
  expect((await again.find({ key: 'safe-mode' }))?.text).toBe(UNLOCKED)
  await again.unmount()
})
