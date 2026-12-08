import { expect, test } from 'claude-code/testing'

import { BAND, REG_LANGUAGES, mount, settled } from './kit'
import type { World } from './kit'

type Ui = Awaited<ReturnType<typeof mount>>['ui']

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

const prop = async (ui: Ui, name: string) =>
  ((await ui.find({ key: 'brief' }))?.props as Record<string, unknown> | undefined)?.[name]

test('the replies select sits at the right edge, just before the off button', async ($, on) => {
  const off = await mount($, on)
  expect(await row(off.ui)).toEqual([['safe-mode', 'mode'], ['brief']])
  expect((await off.ui.find({ type: 'Box' }))?.props).toMatchObject({ justifyContent: 'space-between' })
  await off.ui.unmount()

  const enabled = await $.ui.mount({ ...BAND, surface: 'desktop', requestId: 'enabled' })
  off.state.enabled = true
  await $.prompt.submit({ text: 'again', wait: false, origin: { kind: 'composer' } })
  await settled(async () => (await enabled.find({ key: 'executor' })) !== undefined)
  expect(await row(enabled)).toEqual([['safe-mode', 'executor'], ['brief', 'mode']])
  await enabled.unmount()
})

test('in Spanish the select reads Respuestas: Normales or Breves', async ($, on) => {
  const { ui } = await mount($, on, { registry: REG_LANGUAGES })
  expect(await prop(ui, 'label')).toBe('Respuestas')
  expect(await prop(ui, 'value')).toBe('normal')
  const options = (await prop(ui, 'options')) as { value: string; label: string }[]
  expect(options.map(option => `${option.value}:${option.label}`)).toEqual([
    'normal:Normales',
    'brief:Breves',
  ])
  await ui.unmount()
})

test('picking Brief turns brief replies on at once, and Normal turns them off', async ($, on) => {
  const { state, ui } = await mount($, on)
  await ui.select({ key: 'brief', value: 'brief' })
  await settled(async () => state.calls.includes('brief on'))
  expect(state.brief).toBe(true)
  expect(await prop(ui, 'value')).toBe('brief')

  await ui.select({ key: 'brief', value: 'normal' })
  await settled(async () => state.calls.includes('brief off'))
  expect(state.brief).toBe(false)
  expect(await prop(ui, 'value')).toBe('normal')
  await ui.unmount()
})

test('/anvil-brief flips brief replies and says what they are now', async ($, on) => {
  const { state } = await mount($, on, { registry: REG_LANGUAGES })
  expect((await $.command.run({ command: 'anvil-brief' })).text).toBe(
    'Respuestas breves activadas: el agente va directo a la respuesta.',
  )
  expect(state.brief).toBe(true)
  expect((await $.command.run({ command: 'anvil-brief' })).text).toBe(
    'Respuestas breves desactivadas: el agente responde con su largo normal.',
  )
  expect(state.brief).toBe(false)
})

test('an anvil without brief replies draws the band as before', async ($, on) => {
  const { ui } = await mount($, on, { isBriefMissing: true })
  expect(await ui.find({ key: 'brief' })).toBeUndefined()
  expect(await row(ui)).toEqual([['safe-mode', 'mode']])
  await ui.unmount()
})

test('the select follows the agent switching brief replies from the shell', async ($, on) => {
  const shell: { world?: World } = {}
  on('tool.call', (_, e) => {
    // The person asked for brief replies and the agent ran the switch.
    if (shell.world && e.tool === 'PowerShell' && e.command.includes('brief on')) {
      shell.world.brief = true
    }

    return { result: { stdout: '', stderr: '', interrupted: false } }
  })
  const { state } = await mount($, on)
  shell.world = state

  const before = state.calls.length
  await $.tool.call({ tool: 'PowerShell', command: 'anvil brief on' })
  expect(state.calls.slice(before)).toEqual(['brief status --json'])

  const again = await $.ui.mount({ ...BAND, surface: 'desktop', requestId: 'again' })
  expect(((await again.find({ key: 'brief' }))?.props as { value?: string })?.value).toBe('brief')
  await again.unmount()
})
