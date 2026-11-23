// The Jira card's change probe (jira.ts): every 30 s one cheap search of the card's keys and the story's subtasks, only
// their `updated`, never cached; a full read past the cache only when an `updated` or the set of keys differs from the last
// one (the maintainer, 2026-11-05: "I don't want that 2 min sync is not fast enough, if you can optimize, please do")
import type { On } from 'claude-code'
import { expect, test } from 'claude-code/testing'
import type { Engine } from 'claude-code/testing'
import { FIXTURE, held, mount, picked, settle, start, stubs } from './kit.ts'
import type { World } from './engine.ts'

const JIRA = FIXTURE.f.jira!
const ISSUES = JIRA.issues!
const probes = (world: World) => world.fetched!.filter((u) => u.includes('fields=updated'))
const moved = (key: string, updated = '2026-11-05T12:30:00+0000') => FIXTURE.with({ jira: { ...JIRA, issues: { ...ISSUES, [key]: { ...ISSUES[key]!, updated } } } })
const fullReads = (world: World) => world.fetched!.filter((u) => u.includes('fields=summary') && u.includes('ABC-100')).length   // the search of the story and its subtasks

// A board whose first Jira read is done and counted out
async function warm($: Engine, on: On, opts: Parameters<typeof stubs>[1] = {}) {
  const { calls, clock, world } = stubs(on, { store: picked(), ...opts })
  world.fetched = []
  await start($)
  await clock.advance(3000)
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  world.fetched = []
  return { clock, world, calls }
}
// The clock moved until `n` more probes were made and finished: each quiet one doubles the wait (30 s, 1 min, 2 min ...),
// a change brings it back to 30 s (backoff.ts)
async function ticks(clock: Awaited<ReturnType<typeof warm>>['clock'], world: World, n: number) {
  const target = probes(world).length + n
  for (let t = 0; t < 20 * 60 * 1000 && probes(world).length < target; t += 1000) await clock.advance(1000)
  await settle(clock, () => false, 500)                                     // a full read it started, finished
}

test('a probe that finds a changed updated makes one full read, past the cache', async ($, on) => {
  const { clock, world } = await warm($, on)
  world.fake = FIXTURE.with({ jira: { ...JIRA, issues: { ...ISSUES, 'ABC-102': { ...ISSUES['ABC-102']!, updated: '2026-11-05T12:30:00+0000' } } } })
  await ticks(clock, world, 1)
  expect(probes(world).length).toBe(1)
  expect(fullReads(world)).toBe(1)
  await ticks(clock, world, 2)                                              // what changed was read: quiet again
  expect(fullReads(world)).toBe(1)
})

test('a probe that finds nothing changed makes no full read, tick after tick', async ($, on) => {
  const { clock, world } = await warm($, on)
  await ticks(clock, world, 3)
  expect(probes(world).length).toBe(3)
  expect(world.fetched!.length).toBe(3)                                     // the probes and nothing else
  expect(fullReads(world)).toBe(0)
})

test('a new subtask key, or a removed one, makes a full read, once', async ($, on) => {
  const added = await warm($, on)
  const extra = { ...ISSUES['ABC-103']!, key: 'ABC-104', updated: '2026-11-05T12:31:00+0000' }
  added.world.fake = FIXTURE.with({ jira: { ...JIRA, issues: { ...ISSUES, 'ABC-104': extra }, children: { 'ABC-100': ['ABC-104'] } } })
  await ticks(added.clock, added.world, 3)       // the card's subtasks come from the story's export, so the card never shows the new key: no read at every tick
  expect(fullReads(added.world)).toBe(1)
})

test('a subtask gone from Jira makes a full read, once', async ($, on) => {
  const { clock, world } = await warm($, on)
  const { 'ABC-103': _gone, ...rest } = ISSUES
  world.fake = FIXTURE.with({ jira: { ...JIRA, issues: rest } })
  await ticks(clock, world, 3)
  expect(fullReads(world)).toBe(1)
})

test('the probe never reads the cache, nor writes one', async ($, on) => {
  const { clock, world } = await warm($, on)
  await clock.advance(60000)                                                // the closed board's own read, at the first minute, writes gh's cache
  await settle(clock, () => false, 500)
  world.fetched = []
  const before = new Set(world.written.keys())
  await ticks(clock, world, 2)                                              // two probes inside the 2 minutes a cached answer would live
  expect(probes(world).length).toBe(2)
  expect([...world.written.keys()].filter((k) => !before.has(k))).toEqual([])
  const sent = probes(world)
  expect(sent.every((u) => u.includes('/search/jql') && !u.includes('/myself'))).toBe(true)
})

test('with nothing changed, a full read at the first probe 4 minutes after the last, for what the probe cannot see: a linked ticket\'s PRs', async ($, on) => {
  const { clock, world } = await warm($, on)
  await ticks(clock, world, 3)                                              // probes at 30 s, 1.5 min and 3.5 min
  expect(fullReads(world)).toBe(0)
  for (let t = 0; t < 5 * 60 * 1000 && !fullReads(world); t += 1000) await clock.advance(1000)
  await settle(clock, () => false, 500)
  expect(probes(world).length).toBe(3)                                      // the probe 4 minutes on reads in full instead of asking
  expect(fullReads(world)).toBe(1)
})

test('a changed subtask saves the story\'s exports once, and the next probe saves none', async ($, on) => {
  const store = picked()
  const { clock, world } = await warm($, on, { store })
  world.fake = moved('ABC-102')
  await ticks(clock, world, 3)
  expect(world.synced).toEqual(['ABC-100'])
  expect((store.get('jiraSynced:ABC-100') as Record<string, string>)['ABC-102']).toBe('2026-11-05T12:30:00+0000')
})

test('nothing changed: no save, tick after tick', async ($, on) => {
  const { clock, world } = await warm($, on)
  await ticks(clock, world, 3)
  expect(world.synced).toEqual([])
})

test('a linked ticket that changed reads the card but saves nothing', async ($, on) => {
  const { clock, world } = await warm($, on)
  world.fake = moved('ABC-200')
  await ticks(clock, world, 1)
  expect(fullReads(world)).toBe(1)
  expect(world.synced).toEqual([])
})

test('a new subtask in Jira saves the story once', async ($, on) => {
  const { clock, world } = await warm($, on)
  const extra = { ...ISSUES['ABC-103']!, key: 'ABC-104', updated: '2026-11-05T12:31:00+0000' }
  world.fake = FIXTURE.with({ jira: { ...JIRA, issues: { ...ISSUES, 'ABC-104': extra }, children: { 'ABC-100': ['ABC-104'] } } })
  await ticks(clock, world, 3)
  expect(world.synced.length).toBe(1)
})

test('a kept time from an earlier session that differs saves the story at the first probe', async ($, on) => {
  const store = picked()
  const kept = Object.fromEntries(Object.entries(ISSUES).filter(([, v]) => v).map(([k, v]) => [k, v.updated]))
  kept['ABC-101'] = '2026-01-01T00:00:00+0000'
  store.set('jiraSynced:ABC-100', kept)
  const { clock, world } = await warm($, on, { store })
  await ticks(clock, world, 1)
  expect(world.synced.length).toBe(1)
})

test('a failed save is not retried until a ticket changes again', async ($, on) => {
  const store = picked()
  const { clock, world } = await warm($, on, { store })
  world.syncFails = true
  world.fake = moved('ABC-102')
  await ticks(clock, world, 3)
  expect(world.synced.length).toBe(1)
  expect(store.has('jiraSynced:ABC-100')).toBe(false)
  world.fake = moved('ABC-102', '2026-11-05T12:40:00+0000')
  await ticks(clock, world, 1)
  expect(world.synced.length).toBe(2)
})

// The save takes up to 120 s, and a read that began before it saw the old exports (the review of part 5)
test('a read that runs while the save is made does not stand in for the read after the save', async ($, on) => {
  const { clock, world } = await warm($, on)
  const ui = await mount($)
  const gate = held()
  world.fake = moved('ABC-102')
  world.hold = { http: gate.until }
  for (let t = 0; t < 60000 && probes(world).length === 0; t += 1000) await clock.advance(1000)   // the probe's search, held
  await ui.press({ key: 'refresh' })                                        // a read starts while the call runs
  world.hold = {}
  gate.go()
  await settle(clock, () => fullReads(world) >= 2, 20000)
  expect(world.synced).toEqual(['ABC-100'])
  expect(fullReads(world)).toBe(2)                                          // the Refresh's read, and one more after the save
})
