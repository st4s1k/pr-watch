// The pace of the reads (backoff.ts, pause.ts): GitHub and Jira are asked after a wait that doubles for each read that
// finds nothing changed, 30 s up to 15 min, and goes back to 30 s on a change or a press; nothing stops by itself, only
// the Pause button, until Resume; the pause is kept in $.store for the board's own session (the maintainer, 2026-11-09:
// "ticketboard refresh should never stop, just backoff, and as soon as changes happen, reset refresh timer to the lowest
// interval again"; 2026-11-08: "its per ticket board backoff and pause").
import { expect, test } from 'claude-code/testing'
import { pausedLine } from '../hooks/backoff.ts'
import { FIXTURE, ghAsked, has, hasNot, mount, opened, picked, settle, start, stubs, command, told } from './kit.ts'
import type { Calls } from './kit.ts'
import type { World } from './engine.ts'

type Clock = Awaited<ReturnType<typeof stubs>>['clock']
const S = 1000
const JIRA = FIXTURE.f.jira!
const probes = (world: World) => world.fetched!.filter((u) => u.includes('fields=updated')).length
// At the top wait every tick is the 4-minute backstop's full read, not a probe: both are Jira asked
const jiraAsked = (world: World) => probes(world) + world.fetched!.filter((u) => u.includes('fields=summary') && u.includes('ABC-100')).length
// Everything the mod asked of the outside: programs run and Jira's URLs
const asked = (calls: Calls, world: World) => calls.runs.length + (world.fetched || []).length
const merged = () => FIXTURE.with({ prs: { ...FIXTURE.f.prs!, 'feature/ABC-101': { ...FIXTURE.f.prs!['feature/ABC-101']!, state: 'MERGED' } } })

// The clock moved `ms`, `step` at a time so that each read a timer started can end
async function pass(clock: Clock, ms: number, step = S) {
  for (let t = 0; t < ms; t += step) {
    await clock.advance(step - 10)
    await clock.advance(10)                                   // a moment for the read the step started
  }
}
const LONG = { timeoutMs: 120000 }
// Until `count` stays the same for 5 s: the read that began has ended
async function ended(clock: Clock, count: () => number) {
  for (let still = 0, last = count(); still < 5; last = count()) {
    await pass(clock, S)
    still = count() === last ? still + 1 : 0
  }
}

test('GitHub is asked after 30 s, then 1 min, then 2 min: each quiet read doubles the wait', LONG, async ($, on) => {
  const { calls, clock } = stubs(on)
  await opened($)
  await pass(clock, 5 * S)
  const a0 = ghAsked(calls)
  await pass(clock, 30 * S)                                   // t = 35 s: the first check, 30 s after opening
  const a1 = ghAsked(calls)
  expect(a1).toBeGreaterThan(a0)
  await pass(clock, 50 * S)                                   // t = 85 s: the next waits 60 s from the first
  expect(ghAsked(calls)).toBe(a1)
  await pass(clock, 20 * S)                                   // t = 105 s
  const a2 = ghAsked(calls)
  expect(a2).toBeGreaterThan(a1)
  await pass(clock, 100 * S)                                  // the next waits 120 s
  expect(ghAsked(calls)).toBe(a2)
  await pass(clock, 30 * S)
  expect(ghAsked(calls)).toBeGreaterThan(a2)
})

test('a change on GitHub goes back to 30 s', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on)
  await opened($)
  await pass(clock, 5 * S)
  await pass(clock, 30 * S)
  await pass(clock, 60 * S)                                   // two quiet checks: the wait is 2 min
  const quiet = ghAsked(calls)
  world.fake = merged()
  for (let t = 0; t < 200 * S && ghAsked(calls) === quiet; t += S) await pass(clock, S)   // the check that finds the change
  await ended(clock, () => ghAsked(calls))
  const found = ghAsked(calls)
  await pass(clock, 20 * S)
  expect(ghAsked(calls)).toBe(found)
  await pass(clock, 20 * S)                                   // 30 s after it
  expect(ghAsked(calls)).toBeGreaterThan(found)
})

test('a press on the pane goes back to 30 s', async ($, on) => {
  const { calls, clock } = stubs(on)
  const ui = await opened($)
  await pass(clock, 35 * S)
  await pass(clock, 65 * S)                                   // two quiet checks: the wait is 2 min
  await ui.press({ key: 'view-stories' })                     // a press that reads nothing
  const before = ghAsked(calls)
  await pass(clock, 40 * S)
  expect(ghAsked(calls)).toBeGreaterThan(before)
})

test('Jira is probed after 30 s, then 1 min, then 2 min; a change goes back to 30 s', LONG, async ($, on) => {
  const { clock, world, calls } = stubs(on, { store: picked() })
  world.fetched = []
  await start($)
  await pass(clock, 4 * S)
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  world.fetched = []
  await pass(clock, 35 * S)
  expect(probes(world)).toBe(1)
  await pass(clock, 50 * S)                                   // t = 85 s: the next is 60 s after the first
  expect(probes(world)).toBe(1)
  await pass(clock, 20 * S)
  expect(probes(world)).toBe(2)
  await pass(clock, 100 * S)                                  // 120 s after the second
  expect(probes(world)).toBe(2)
  await pass(clock, 25 * S)
  expect(probes(world)).toBe(3)
  const issues = JIRA.issues!
  world.fake = FIXTURE.with({ jira: { ...JIRA, issues: { ...issues, 'ABC-102': { ...issues['ABC-102']!, updated: '2026-11-08T12:30:00+0000' } } } })
  await pass(clock, 240 * S)                                  // the probe that sees it
  const found = probes(world)
  await pass(clock, 35 * S)
  expect(probes(world)).toBe(found + 1)                       // 30 s after
})

test('nothing stops by itself: after 45 quiet minutes Jira is still asked every 15 min, and a change goes back to 30 s', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on, { store: picked() })
  world.fetched = []
  await start($)
  await pass(clock, 45 * 60 * S, 60 * S)
  expect(calls.status.at(-1)).not.toMatch(/^Paused/)
  world.fetched = []
  const before = ghAsked(calls)
  await pass(clock, 3600 * S, 60 * S)
  expect(jiraAsked(world)).toBeGreaterThanOrEqual(3)          // a few an hour at the top wait, not 120 as at 30 s
  expect(jiraAsked(world)).toBeLessThanOrEqual(8)
  expect(ghAsked(calls)).toBeGreaterThan(before)              // and GitHub too
  const issues = JIRA.issues!
  world.fake = FIXTURE.with({ jira: { ...JIRA, issues: { ...issues, 'ABC-102': { ...issues['ABC-102']!, updated: '2026-11-09T12:30:00+0000' } } } })
  const quiet = jiraAsked(world)
  for (let t = 0; t < 1000 * S && jiraAsked(world) === quiet; t += 30 * S) await pass(clock, 30 * S, 30 * S)   // the probe that sees it
  await ended(clock, () => jiraAsked(world))
  const found = jiraAsked(world)
  await pass(clock, 90 * S, 30 * S)                           // asked again within a minute or two, not 15 min on
  expect(jiraAsked(world)).toBeGreaterThan(found)
})

test('a hand pause is kept with by: hand and says "Paused by you at HH:MM"; an old auto-pause record is dropped on load', async ($, on) => {
  const store = new Map<string, unknown>([...told(), ['paused:s-own', { on: true, since: 1000 }]])
  const { calls, clock, world } = stubs(on, { store })
  world.fetched = []
  const ui = await opened($)
  await pass(clock, 12 * S)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')   // the old record did not pause it
  await hasNot(ui, /^Paused/)
  await ui.press({ key: 'pause' })
  const t = clock.now()
  expect(store.get('paused:s-own')).toMatchObject({ on: true, by: 'hand', since: t })
  expect(calls.status.at(-1)).toBe(pausedLine(t))
  expect(calls.status.at(-1)).toMatch(/^Paused by you at \d\d:\d\d$/)
})

test('Pause stops every read at once, Resume reads once at once and goes on at 30 s; the pane head says so', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:0']]])
  const { calls, clock, world } = stubs(on, { store })
  world.fetched = []
  const ui = await opened($)
  await pass(clock, 5 * S)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')
  await hasNot(ui, /^Paused:/)
  await ui.press({ key: 'pause' })
  const t = clock.now()
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Resume')
  await has(ui, pausedLine(t))
  expect(store.get('paused:s-own')).toMatchObject({ on: true })
  expect(calls.status.at(-1)).toBe(pausedLine(t))
  const before = asked(calls, world)
  await pass(clock, 600 * S)                                  // ten minutes, pane open
  expect(asked(calls, world)).toBe(before)
  await ui.press({ key: 'pause' })
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')
  expect(store.get('paused:s-own')).toMatchObject({ on: false })
  await settle(clock, () => asked(calls, world) > before, 3000)
  expect(asked(calls, world)).toBeGreaterThan(before)         // read once, right away
  await hasNot(ui, /^Paused:/)
  expect(calls.status.at(-1)).not.toMatch(/^Paused/)
  const resumed = ghAsked(calls)
  await pass(clock, 35 * S)
  expect(ghAsked(calls)).toBeGreaterThan(resumed)             // and the wait is 30 s again
})

test('opening the pane while paused reads once, then stays paused', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:0']], ['paused:s-own', { on: true, since: 1000, by: 'hand' }]])
  const { calls, clock, world } = stubs(on, { store })
  world.fetched = []
  await start($)
  await pass(clock, 10 * S)
  const before = asked(calls, world)
  await command($)
  const ui = await mount($)
  await settle(clock, () => false, 500)
  expect(asked(calls, world)).toBeGreaterThan(before)         // fresh data
  await has(ui, /^Paused by you at /)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Resume')
  const shown = asked(calls, world)
  await pass(clock, 300 * S)
  expect(asked(calls, world)).toBe(shown)
})
