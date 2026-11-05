// The Jira card's change probe (jira.ts): every 30 s one cheap search of the card's keys and the story's subtasks, only
// their `updated`, never cached; a full read past the cache only when an `updated` or the set of keys differs from the last
// one (the maintainer, 2026-11-05: "I don't want that 2 min sync is not fast enough, if you can optimize, please do")
import type { On } from 'claude-code'
import { expect, test } from 'claude-code/testing'
import type { Engine } from 'claude-code/testing'
import { FIXTURE, settle, start, stubs } from './kit.ts'
import type { World } from './engine.ts'

const TICK = 30 * 1000
const JIRA = FIXTURE.f.jira!
const ISSUES = JIRA.issues!
const probes = (world: World) => world.fetched!.filter((u) => u.includes('fields=updated'))
const fullReads = (world: World) => world.fetched!.filter((u) => u.includes('fields=summary') && u.includes('ABC-100')).length   // the search of the story and its subtasks

// A board whose first Jira read is done and counted out
async function warm($: Engine, on: On) {
  const { calls, clock, world } = stubs(on)
  world.fetched = []
  await start($)
  await clock.advance(3000)
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  world.fetched = []
  return { clock, world }
}
// The clock moved one probe at a time, `n` times, each probe finished
async function ticks(clock: Awaited<ReturnType<typeof warm>>['clock'], world: World, n: number) {
  for (let i = 1; i <= n; i++) {
    await clock.advance(TICK)
    await settle(clock, () => probes(world).length >= i)
  }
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
  const before = new Set(world.written.keys())
  await ticks(clock, world, 3)                                              // three probes inside the 2 minutes a cached answer would live
  expect(probes(world).length).toBe(3)
  expect([...world.written.keys()].filter((k) => !before.has(k))).toEqual([])
  const sent = probes(world)
  expect(sent.every((u) => u.includes('/search/jql') && !u.includes('/myself'))).toBe(true)
})

test('with nothing changed, one full read every 20 minutes, for what the probe cannot see: a linked ticket\'s PRs', async ($, on) => {
  const { clock, world } = await warm($, on)
  await ticks(clock, world, 39)
  expect(fullReads(world)).toBe(0)
  await ticks(clock, world, 1)
  expect(probes(world).length).toBe(39)                                      // the 40th tick reads in full instead of asking
  expect(fullReads(world)).toBe(1)
})
