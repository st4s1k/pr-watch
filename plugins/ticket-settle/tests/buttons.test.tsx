import type { On } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'

const footer = (modes: string[]) =>
  ({ plugin: 'ticket-settle', component: 'SessionMode', requestId: 'ticket-settle', surface: 'terminal', viewport: { columns: 100, rows: 30 }, props: { modes } }) as never

function world(on: On, env?: string) {
  const seen = { runs: [] as string[], registered: [] as string[], files: new Set<string>() }
  on('session.start', (_$, e) => ({ cwd: e.cwd }))
  on('tool.register', () => ({ value: undefined }) as never)
  on('env.get', (_$, e) => ({ value: e.name === 'HOME' ? '/home' : env }) as never)
  on('session.root', () => ({ value: '/svc' }) as never)
  on('fs.exists', (_$, e) => ({ value: seen.files.has(e.path) }) as never)
  on('command.register', (_$, e) => (seen.registered.push(e.name), { value: { command: e.name } }) as never)
  on('command.run', (_$, e) => (seen.runs.push(`${e.command} ${e.args}`), {}))
  on('ui.render', ($, e) => {
    const { Text } = $.ui.resolve(e)
    return <Text>{(e.props as { modes: string[] }).modes.join(' & ')}</Text>
  })
  return { seen, clock: mock.clock(on) }
}
type Engine = Parameters<Extract<Parameters<typeof test>[1], (...a: never[]) => unknown>>[0]
const start = ($: Engine, isInteractive = true) => $.session.start({ cwd: '/svc', surface: null, isInteractive })
const labels = (drawn: unknown) => [...JSON.stringify(drawn).matchAll(/"label":"([^"]*)"/g)].map((m) => m[1])

test('a served session draws handover then settle, before all that the row already holds, a usage line included', async ($, on) => {
  const { seen } = world(on)
  await start($)
  const ui = await $.ui.mount(footer(['week 30 %']))
  const drawn = await ui.drawn()
  expect(labels(drawn)).toEqual(['handover', 'settle'])
  const text = JSON.stringify(drawn)
  expect(text).toContain('week 30 %')
  expect(text.indexOf('"label":"settle"')).toBeLessThan(text.indexOf('week 30 %'))
  expect(seen.registered).toEqual(['settle', 'handover'])
  await ui.unmount()
})

for (const [why, env, isInteractive, skills] of [
  ['a project handover skill', undefined, true, ['handover']],
  ['a project settle skill', undefined, true, ['settle']],
  ['both project skills', undefined, true, ['settle', 'handover']],
  ['PR_WATCH_BACKGROUND', 'build-ZZZ-1', true, []],
  ['claude -p', undefined, false, []],
] as const) {
  test(`no button is drawn with ${why}`, async ($, on) => {
    const { seen } = world(on, env)
    for (const name of skills) seen.files.add('/svc/.claude/skills/' + name)
    await start($, isInteractive)
    const ui = await $.ui.mount(footer(['focus']))
    expect(labels(await ui.drawn())).toEqual([])
    expect(await ui.find({ type: 'Text', text: 'focus' })).toBeDefined()
    await ui.unmount()
  })
}

for (const name of ['handover', 'settle']) {
  test(`a press on ${name} does what typing /${name} does`, async ($, on) => {
    const { seen, clock } = world(on)
    await start($)
    await $.command.run({ command: name, args: '' } as never)
    await clock.advance(5)
    const typed = seen.runs.splice(0)
    const ui = await $.ui.mount(footer([]))
    await ui.press({ key: name })
    await clock.advance(5)
    expect(typed.length).toBe(1)
    expect(seen.runs).toEqual(typed)
    await ui.unmount()
  })
}
