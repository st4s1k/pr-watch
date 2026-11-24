// The pace of the reads (the program's pace.rs, pause.ts): GitHub and Jira are asked after a wait that doubles for each read that
// finds nothing changed, 30 s up to 15 min, and goes back to 30 s on a change or a press; nothing stops by itself, only
// the Pause button, until Resume; the pause is kept in $.store for the board's own session (the maintainer, 2026-11-09:
// "ticketboard refresh should never stop, just backoff, and as soon as changes happen, reset refresh timer to the lowest
// interval again"; 2026-11-08: "its per ticket board backoff and pause").
import { expect, test } from 'claude-code/testing'
import { pausedLine } from '../hooks/text.ts'
import { asks, called, ghAsked, has, hasNot, held, mount, opened, picked, settle, start, STAMPS, stubs, command, told } from './kit.ts'
import type { Calls } from './kit.ts'
import type { World } from './engine.ts'

type Clock = Awaited<ReturnType<typeof stubs>>['clock']
const S = 1000
const probes = (calls: Calls) => called(calls, 'jira-probe').length
// At the top wait every tick is the 4-minute backstop's full read, not a probe: both are Jira asked
const jiraAsked = (calls: Calls) => probes(calls) + called(calls, 'jira').length
// Everything the mod asked of the outside: the program's runs, but `moves` (which only turns a card it has into news) and
// `pace` (which only counts the waits)
const asked = (calls: Calls) => calls.runs.length - called(calls, 'moves').length - called(calls, 'pace').length

// Jira moved: a linked ticket and a subtask are Done. The probe sees their times, and a full read gives the card of that world
function jiraMoves(world: World, at: string) {
  world.scenario = 'a linked ticket moved to Done'
  world.stamps = { ...STAMPS, 'ABC-102': at, 'ABC-200': at }
}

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
  world.scenario = 'a PR merged'
  await pass(clock, 11 * S)                                   // the local read in these seconds finds the change
  const found = ghAsked(calls)
  await pass(clock, 15 * S)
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

test('the read a press causes is told the lowest wait, not the long one from before the press', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })                     // (a press: the waits start again from 30 s)
  await pass(clock, 35 * S)
  await pass(clock, 65 * S)                                   // two quiet checks: the wait is 2 min
  expect(asks(calls, 'board').at(-1).wait_ms).toBeGreaterThan(30000)
  const before = asks(calls, 'board').length
  const gate = held()
  world.hold = { pace: gate.until }                           // the program is slow to give the lowest waits
  const pressed = ui.press({ key: 'pick-ABC-110' })           // a story row: it reads the board
  await clock.advance(100)
  gate.go()
  await pressed
  const after = asks(calls, 'board').slice(before)
  expect(after.length).toBeGreaterThan(0)
  expect(after.map((ask) => ask.wait_ms)).toEqual(after.map(() => 30000))
})

test('Jira is probed after 30 s, then 1 min, then 2 min; a change goes back to 30 s', LONG, async ($, on) => {
  const { clock, world, calls } = stubs(on, { store: picked() })
  await start($)
  await pass(clock, 4 * S)
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  calls.runs.length = 0                                       // counted from here
  await pass(clock, 35 * S)
  expect(probes(calls)).toBe(1)
  await pass(clock, 50 * S)                                   // t = 85 s: the next is 60 s after the first
  expect(probes(calls)).toBe(1)
  await pass(clock, 20 * S)
  expect(probes(calls)).toBe(2)
  await pass(clock, 100 * S)                                  // 120 s after the second
  expect(probes(calls)).toBe(2)
  await pass(clock, 25 * S)
  expect(probes(calls)).toBe(3)
  jiraMoves(world, '2026-11-08T12:30:00+0000')
  await pass(clock, 240 * S)                                  // the probe that sees it
  const found = probes(calls)
  await pass(clock, 35 * S)
  expect(probes(calls)).toBe(found + 1)                       // 30 s after
})

test('nothing stops by itself: after 45 quiet minutes Jira is still asked every 15 min, and a change goes back to 30 s', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on, { store: picked() })
  await start($)
  await pass(clock, 45 * 60 * S, 60 * S)
  expect(calls.status.at(-1)).not.toMatch(/^Paused/)
  calls.runs.length = 0                                       // counted from here
  await pass(clock, 3600 * S, 60 * S)
  expect(jiraAsked(calls)).toBeGreaterThanOrEqual(3)          // a few an hour at the top wait, not 120 as at 30 s
  expect(jiraAsked(calls)).toBeLessThanOrEqual(8)
  expect(asks(calls, 'board').some((ask) => ask.wait_ms >= 900000)).toBe(true)   // and the board too, told the wait: GitHub's answer is kept the whole of it
  jiraMoves(world, '2026-11-09T12:30:00+0000')
  const quiet = jiraAsked(calls)
  for (let t = 0; t < 1000 * S && jiraAsked(calls) === quiet; t += 30 * S) await pass(clock, 30 * S, 30 * S)   // the probe that sees it
  await ended(clock, () => jiraAsked(calls))
  const found = jiraAsked(calls)
  await pass(clock, 90 * S, 30 * S)                           // asked again within a minute or two, not 15 min on
  expect(jiraAsked(calls)).toBeGreaterThan(found)
})

test('a hand pause is kept with by: hand and says "Paused by you at HH:MM"; an old auto-pause record is dropped on load', async ($, on) => {
  const store = new Map<string, unknown>([...told(), ['paused:s-own', { on: true, since: 1000 }]])
  const { calls, clock } = stubs(on, { store })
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
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:1']]])
  const { calls, clock } = stubs(on, { store })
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
  const before = asked(calls)
  await pass(clock, 600 * S)                                  // ten minutes, pane open
  expect(asked(calls)).toBe(before)
  await ui.press({ key: 'pause' })
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')
  expect(store.get('paused:s-own')).toMatchObject({ on: false })
  await settle(clock, () => asked(calls) > before, 3000)
  expect(asked(calls)).toBeGreaterThan(before)         // read once, right away
  await hasNot(ui, /^Paused:/)
  expect(calls.status.at(-1)).not.toMatch(/^Paused/)
  const resumed = ghAsked(calls)
  await pass(clock, 35 * S)
  expect(ghAsked(calls)).toBeGreaterThan(resumed)             // and the wait is 30 s again
})

test('opening the pane while paused reads once, then stays paused', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:1']], ['paused:s-own', { on: true, since: 1000, by: 'hand' }]])
  const { calls, clock } = stubs(on, { store })
  await start($)
  await pass(clock, 10 * S)
  const before = asked(calls)
  await command($)
  const ui = await mount($)
  await settle(clock, () => false, 500)
  expect(asked(calls)).toBeGreaterThan(before)                // fresh data
  await has(ui, /^Paused by you at /)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Resume')
  const shown = asked(calls)
  await pass(clock, 300 * S)
  expect(asked(calls)).toBe(shown)
})

// The program is the only one that counts the waits: when it cannot be asked, the board keeps the wait it has
test('a failed pace call keeps the wait: the GitHub read still comes every 30 s', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on)
  await opened($)
  await pass(clock, 5 * S)
  world.fails = { pace: 'usage' }                             // from here the program gives no waits
  await pass(clock, 35 * S)                                   // the first check, 30 s after opening
  const first = ghAsked(calls)
  await pass(clock, 35 * S)                                   // a quiet read would double the wait: this one does not
  const second = ghAsked(calls)
  expect(second).toBeGreaterThan(first)
  await pass(clock, 35 * S)
  expect(ghAsked(calls)).toBeGreaterThan(second)
})

// An older program has no such word: nothing is read on a timer, the pane promises no countdown, and the board asks again
// every 30 s, so once the program is new the reads start by themselves (no press needed)
test('no pace from the program: no timer reads and no countdown, until it answers; then the reads come by themselves', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on)
  world.fails = { pace: 'usage' }
  const ui = await opened($)
  await pass(clock, 5 * S)                                    // the first read, a second after the start
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')   // the board is drawn
  await hasNot(ui, /↻/)                                       // with no wait, no countdown
  const before = asked(calls)
  await pass(clock, 300 * S)                                  // five minutes, pane open: no GitHub, Jira, URL or local read
  expect(asked(calls)).toBe(before)
  await hasNot(ui, /↻/)
  expect(called(calls, 'pace').length).toBeGreaterThan(2)       // but it keeps asking
  delete world.fails                                          // the new program is set up
  const gh = ghAsked(calls)
  await pass(clock, 70 * S)                                   // one ask within 30 s, then the lowest wait of 30 s
  expect(asked(calls)).toBeGreaterThan(before)                // the timers read again
  expect(ghAsked(calls)).toBeGreaterThan(gh)                  // GitHub too
  await has(ui, /↻ \d+s/)                                     // and the pane counts down again
})
