// A read asked for while one runs (pr-watch-dev, 2026-10-13: on the dev board a press's result showed, the old state
// came back from a read that began before it, then the result again): the read under way began before the change, so
// one more follows it; and "Starting" holds until the board shows the started story, not the last one
import { expect, test } from 'claude-code/testing'
import { command, FIXTURE, has, mount, opened, sees, settle, start, stubs, type Calls } from './kit.ts'
import { STORY, WORK } from './readkit.ts'

// An answer the test holds back until it lets go
const held = () => { let go!: () => void; const until = new Promise<void>((r) => { go = r }); return { until, go } }
const started = (calls: Calls) => calls.commands.some((c) => c.startsWith('/ticket-workflow'))
const reads = (calls: Calls) => calls.runs.filter((r) => r[0] !== 'gh' && r[0] !== 'curl').length   // the board's own, not Jira's or a check's

test('a pick while a Jira read runs reads Jira again for the picked story at once, not 2 minutes later', async ($, on) => {
  const { clock, world } = stubs(on)
  world.fetched = []
  const jira = held()
  world.hold = { http: jira.until }
  await start($)
  await settle(clock, () => world.fetched!.length > 0, 5000)               // ABC-100's first Jira read, held
  await command($, 'ABC-110')
  world.hold = {}
  jira.go()
  await settle(clock, () => world.fetched!.some((u) => u.includes('ABC-110')))
  expect(world.fetched!.some((u) => u.includes('ABC-110'))).toBe(true)
})

test('a planning step marked while a read runs shows once that read ends, not at the next one 10 s later', async ($, on) => {
  const fresh = FIXTURE.with({ head: 'main', local: ['main'], refs: { 'acme-invoices': ['main'] }, prs: {}, runs: {} }, { [WORK]: null, [STORY + '/BRIEFING.md']: null })
  const { calls, clock, world } = stubs(on, { fake: fresh })
  on('skill.prompt', ($, e) => ({ text: e.text }))
  await start($)
  await command($, 'ABC-100')
  const ui = await mount($)
  await ui.press({ key: 'offer-show' })
  await sees(ui, clock, 'Check the architecture')
  const local = held()
  world.hold = { run: local.until }
  const before = reads(calls)
  for (let s = 0; s < 11 && reads(calls) === before; s++) await clock.advance(1000)   // the next local read, held
  await $.skill.prompt({ skill: 'check-architecture', text: 'The architecture repo.' })
  world.hold = {}
  local.go()
  await sees(ui, clock, 'Survey the repo', 1000)
})

test('a started ticket says Starting while its read runs, never the last story the board read', async ($, on) => {
  const { calls, clock, world } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.input({ key: 'start-key', text: 'abc-500' })
  const local = held()
  world.hold = { run: local.until }
  await ui.press({ key: 'offer-start' })
  await settle(clock, () => started(calls))
  await clock.advance(2000)                                                    // start.ts's ticks, ABC-100 still read
  await has(ui, 'Starting ')
  world.hold = {}
  local.go()
  await clock.advance(2000)
  await has(ui, 'Starting ')                                                   // no story folder yet: still starting
})
