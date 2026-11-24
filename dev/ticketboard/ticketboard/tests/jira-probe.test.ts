// The Jira card's change probe (jira.ts): every 30 s one cheap search of the card's keys and the story's subtasks, only
// their `updated`, never cached; a full read past the cache only when an `updated` or the set of keys differs from the last
// one (the maintainer, 2026-11-05: "I don't want that 2 min sync is not fast enough, if you can optimize, please do")
import type { On } from 'claude-code'
import { expect, test } from 'claude-code/testing'
import type { Engine } from 'claude-code/testing'
import { called, held, mount, picked, settle, start, stubs, STAMPS } from './kit.ts'
import type { Calls } from './kit.ts'

// Jira's times as the probe sees them after a change: the one moved, or a key more or fewer
const moved = (key: string, updated = '2026-11-05T12:30:00+0000') => ({ ...STAMPS, [key]: updated })
const extra = { ...STAMPS, 'ABC-104': '2026-11-05T12:31:00+0000' }
const LONG = { timeoutMs: 20000 }                                          // each test moves the clock minutes, one second at a time
const probes = (calls: Calls) => called(calls, 'jira-probe').length
const fullReads = (calls: Calls) => called(calls, 'jira').length            // the card read in full: the story, its subtasks and what they link

// A board whose first Jira read is done, the program's runs counted from there
async function warm($: Engine, on: On, opts: Parameters<typeof stubs>[1] = {}) {
  const { calls, clock, world } = stubs(on, { store: picked(), ...opts })
  await start($)
  await clock.advance(3000)
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  calls.runs.length = 0
  return { clock, world, calls }
}
// The clock moved until `n` more probes were made and finished: each quiet one doubles the wait (30 s, 1 min, 2 min ...),
// a change brings it back to 30 s (the program's pace.rs)
async function ticks(clock: Awaited<ReturnType<typeof warm>>['clock'], calls: Calls, n: number) {
  const target = probes(calls) + n
  for (let t = 0; t < 20 * 60 * 1000 && probes(calls) < target; t += 1000) await clock.advance(1000)
  await settle(clock, () => false, 500)                                     // a full read it started, finished
}

test('a probe that finds a changed updated makes one full read, past the cache', LONG, async ($, on) => {
  const { clock, calls, world } = await warm($, on)
  world.stamps = moved('ABC-102')
  await ticks(clock, calls, 1)
  expect(probes(calls)).toBe(1)
  expect(fullReads(calls)).toBe(1)
  await ticks(clock, calls, 2)                                              // what changed was read: quiet again
  expect(fullReads(calls)).toBe(1)
})

test('a probe that finds nothing changed makes no full read, tick after tick', LONG, async ($, on) => {
  const { clock, calls } = await warm($, on)
  await ticks(clock, calls, 3)
  expect(probes(calls)).toBe(3)
  expect(probes(calls) + fullReads(calls)).toBe(3)                          // the probes and no Jira read besides
  expect(fullReads(calls)).toBe(0)
})

test('a new subtask key, or a removed one, makes a full read, once', LONG, async ($, on) => {
  const { clock, calls, world } = await warm($, on)
  world.stamps = extra
  await ticks(clock, calls, 3)       // the card's subtasks come from the story's export, so the card never shows the new key: no read at every tick
  expect(fullReads(calls)).toBe(1)
})

test('a subtask gone from Jira makes a full read, once', LONG, async ($, on) => {
  const { clock, calls, world } = await warm($, on)
  const { 'ABC-103': _gone, ...rest } = STAMPS
  world.stamps = rest
  await ticks(clock, calls, 3)
  expect(fullReads(calls)).toBe(1)
})

test('with nothing changed, a full read at the first probe 4 minutes after the last, for what the probe cannot see: a linked ticket\'s PRs', LONG, async ($, on) => {
  const { clock, calls } = await warm($, on)
  await ticks(clock, calls, 3)                                              // probes at 30 s, 1.5 min and 3.5 min
  expect(fullReads(calls)).toBe(0)
  for (let t = 0; t < 5 * 60 * 1000 && !fullReads(calls); t += 1000) await clock.advance(1000)
  await settle(clock, () => false, 500)
  expect(probes(calls)).toBe(3)                                             // the probe 4 minutes on reads in full instead of asking
  expect(fullReads(calls)).toBe(1)
})

test('a changed subtask saves the story\'s exports once, and the next probe saves none', LONG, async ($, on) => {
  const store = picked()
  const { clock, calls, world } = await warm($, on, { store })
  world.stamps = moved('ABC-102')
  await ticks(clock, calls, 3)
  expect(world.synced).toEqual(['ABC-100'])
  expect((store.get('jiraSynced:ABC-100') as Record<string, string>)['ABC-102']).toBe('2026-11-05T12:30:00+0000')
})

test('nothing changed: no save, tick after tick', LONG, async ($, on) => {
  const { clock, calls, world } = await warm($, on)
  await ticks(clock, calls, 3)
  expect(world.synced).toEqual([])
})

test('a linked ticket that changed reads the card but saves nothing', LONG, async ($, on) => {
  const { clock, calls, world } = await warm($, on)
  world.stamps = moved('ABC-200')
  await ticks(clock, calls, 1)
  expect(fullReads(calls)).toBe(1)
  expect(world.synced).toEqual([])
})

test('a new subtask in Jira saves the story once', LONG, async ($, on) => {
  const { clock, calls, world } = await warm($, on)
  world.stamps = extra
  await ticks(clock, calls, 3)
  expect(world.synced.length).toBe(1)
})

test('a kept time from an earlier session that differs saves the story at the first probe', LONG, async ($, on) => {
  const store = picked()
  store.set('jiraSynced:ABC-100', { ...STAMPS, 'ABC-101': '2026-01-01T00:00:00+0000' })
  const { clock, calls, world } = await warm($, on, { store })
  await ticks(clock, calls, 1)
  expect(world.synced.length).toBe(1)
})

test('a failed save is not retried until a ticket changes again', LONG, async ($, on) => {
  const store = picked()
  const { clock, calls, world } = await warm($, on, { store })
  world.syncFails = true
  world.stamps = moved('ABC-102')
  await ticks(clock, calls, 3)
  expect(world.synced.length).toBe(1)
  expect(store.has('jiraSynced:ABC-100')).toBe(false)
  world.stamps = moved('ABC-102', '2026-11-05T12:40:00+0000')
  await ticks(clock, calls, 1)
  expect(world.synced.length).toBe(2)
})

// The save takes up to 120 s, and a read that began before it saw the old exports (the review of part 5)
test('a read that runs while the save is made does not stand in for the read after the save', LONG, async ($, on) => {
  const { clock, calls, world } = await warm($, on)
  const ui = await mount($)
  const gate = held()
  world.stamps = moved('ABC-102')
  world.hold = { jira: gate.until }
  for (let t = 0; t < 60000 && probes(calls) === 0; t += 1000) await clock.advance(1000)   // the probe's call, held
  await ui.press({ key: 'refresh' })                                        // a read starts while the call runs
  world.hold = {}
  gate.go()
  await settle(clock, () => fullReads(calls) >= 2, 20000)
  expect(world.synced).toEqual(['ABC-100'])
  expect(fullReads(calls)).toBe(2)                                          // the Refresh's read, and one more after the save
})
