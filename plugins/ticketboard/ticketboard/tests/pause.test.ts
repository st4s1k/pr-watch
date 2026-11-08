// The pace of the reads (backoff.ts, pause.ts): GitHub and Jira are asked after a wait that doubles for each read that
// finds nothing changed, 30 s up to 15 min, and goes back to 30 s on a change or a press; two quiet hours, or the Pause
// button, stop every read until Resume; the pause is kept in $.store for every session (the maintainer, 2026-11-08: "button
// plus circuitbreaker-like backoff then auto-pause, if nothing changes").
import { expect, test } from 'claude-code/testing'
import { pausedLine } from '../hooks/backoff.ts'
import { FIXTURE, ghAsked, has, hasNot, mount, opened, settle, start, stubs, command } from './kit.ts'
import type { Calls } from './kit.ts'
import type { World } from './engine.ts'

type Clock = Awaited<ReturnType<typeof stubs>>['clock']
const S = 1000
const JIRA = FIXTURE.f.jira!
const probes = (world: World) => world.fetched!.filter((u) => u.includes('fields=updated')).length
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
  const { clock, world, calls } = stubs(on)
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

test('two hours with nothing changed pause: no reads, the status line says since when', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on)
  world.fetched = []
  await start($)
  const t0 = clock.now()
  await pass(clock, 2 * 3600 * S + 60 * S, 20 * S)
  expect(calls.status.at(-1)).toBe(pausedLine(t0))
  expect(calls.status.at(-1)).toMatch(/^Paused: nothing changed since \d\d:\d\d$/)
  const before = asked(calls, world)
  await pass(clock, 3600 * S, 20 * S)
  expect(asked(calls, world)).toBe(before)                    // an hour, and nothing was asked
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
  expect(store.get('paused')).toMatchObject({ on: true })
  expect(calls.status.at(-1)).toBe(pausedLine(t))
  const before = asked(calls, world)
  await pass(clock, 600 * S)                                  // ten minutes, pane open
  expect(asked(calls, world)).toBe(before)
  await ui.press({ key: 'pause' })
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')
  expect(store.get('paused')).toMatchObject({ on: false })
  await settle(clock, () => asked(calls, world) > before, 3000)
  expect(asked(calls, world)).toBeGreaterThan(before)         // read once, right away
  await hasNot(ui, /^Paused:/)
  expect(calls.status.at(-1)).not.toMatch(/^Paused/)
  const resumed = ghAsked(calls)
  await pass(clock, 35 * S)
  expect(ghAsked(calls)).toBeGreaterThan(resumed)             // and the wait is 30 s again
})

test('opening the pane while paused reads once, then stays paused', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:0']], ['paused', { on: true, since: 1000 }]])
  const { calls, clock, world } = stubs(on, { store })
  world.fetched = []
  await start($)
  await pass(clock, 10 * S)
  const before = asked(calls, world)
  await command($)
  const ui = await mount($)
  await settle(clock, () => false, 500)
  expect(asked(calls, world)).toBeGreaterThan(before)         // fresh data
  await has(ui, /^Paused: nothing changed since /)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Resume')
  const shown = asked(calls, world)
  await pass(clock, 300 * S)
  expect(asked(calls, world)).toBe(shown)
})

test('another session pauses it through $.store, and resumes it', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:0']]])
  const { calls, clock, world } = stubs(on, { store })
  world.fetched = []
  const ui = await opened($)
  await pass(clock, 5 * S)
  store.set('paused', { on: true, since: clock.now() })
  await pass(clock, 6 * S)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Resume')
  expect(calls.status.at(-1)).toMatch(/^Paused: /)
  const before = asked(calls, world)
  store.set('paused', { on: false, since: 0 })
  await pass(clock, 6 * S)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')
  expect(asked(calls, world)).toBeGreaterThan(before)
})
