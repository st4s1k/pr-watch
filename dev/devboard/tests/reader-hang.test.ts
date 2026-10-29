// A stage stuck and the ship that runs (reader/hang.ts, stuckstage.ts, shipping.ts): a ship process with no log line
// shows its Check running since it started, never an older ship's; a Check at 4 h is stuck, amber with its usual time
// and the watchdog (on it, or gave up); a Release within its usual time is not, nor one waiting for its turn at the
// ship lock, nor a fix session while paused; a build past three times its usual, not when the Mac slept most of it,
// its time awake when it did; the watchdog's "unstuck" line for an hour. Made-up lines and git answers only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Building } from '../hooks/model.ts'
import { flight, type FlightInput } from '../hooks/reader/flight.ts'
import { gaveUp, hoursMinutes, shipStage, stuck, unstuck, usually, usuals } from '../hooks/reader/hang.ts'
import { lookOf, stuckIn } from '../hooks/reader/lanehang.ts'
import { shipping } from '../hooks/reader/shipping.ts'
import { LANES } from '../hooks/reader/watchlanes.ts'
import { at, fakeIo } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const io = () => fakeIo({ now: NOW, runs: (argv) => (argv.includes('--format=%s') ? 'Fix the hang. Its story.' : '') })
const input = (more: Partial<FlightInput>): FlightInput =>
  ({ testing: null, building: null, ship: null, rerunning: null, releasing: null, waiting: null, runner: { running: true }, ...more })

// The last ship d0828dd (its Release failed), then 3cf1224 built at 07:59
const LOG = [at('07:00', 'start: Old bug.'), at('07:10', '  build session: READY d0828dd1 Old bug.'),
  at('07:10', '  d0828dd parses (the tests job tests its release)'), at('07:11', '  pushed d0828dd to main'),
  at('07:12', '  release v1.80.0 failed (see x)'), at('07:50', 'start: Fix the hang.'),
  at('07:59', '  build session: READY 3cf1224abc Fix the hang. · 2.00 M units since 2026-10-07T05:50:00Z (90 replies)')]

test('a ship process with no log line shows its Check running since it started, not the last ship', async () => {
  const s = await shipping(io(), LOG, '', null, { sha: '3cf1224abc', secs: 120 })
  expect(s).toMatchObject({ commit: '3cf1224', title: 'Fix the hang', check: 'running', push: 'waits', release: 'waits', running_secs: 120 })
  const f = await flight(io(), LOG, input({ ship: s }))
  expect(f?.item).toBe('Fix the hang')
  expect(f?.stages.map((x) => [x.name, x.state, x.value, x.detail])).toEqual([
    ['Build', 'done', '9', '07:50 – 07:59 · ready'], ['Check', 'running', '2', 'scripts being parsed · since 11:58'],
    ['Push', 'waits', '–', 'after the check'], ['Release', 'waits', '–', 'after the push']])
  expect((await shipping(io(), LOG, '', null))?.commit).toBe('d0828dd')           // no ship runs: the last one in the log
})

test('a Check at 4 h is stuck: amber, how long, its usual time and the watchdog', async () => {
  const s = await shipping(io(), LOG, '', null, { sha: '3cf1224abc', secs: 4 * 3600 })
  const check = async (watched: boolean) => (await flight(io(), LOG, input({ ship: s, watched })))?.stages[1]
  expect(await check(true)).toMatchObject({ name: 'Check', state: 'running', stuck: true, value: 'stuck', unit: '4 h',
    detail: '(usually under 1 min) · the watchdog is on it' })
  expect((await check(false))?.detail).toBe('(usually under 1 min) · the watchdog is not running')
})

test('a Release within its usual time is not stuck; far past it, it is', async () => {
  const pushed = [...LOG, at('11:51', '  3cf1224 parses'), at('11:52', '  pushed 3cf1224 to main')]
  const s = await shipping(io(), pushed, '', { version: 'v1.80.1' }, { sha: '3cf1224abc', secs: 600 })
  expect((await flight(io(), pushed, input({ ship: s })))?.stages.some((x) => x.stuck)).toBe(false)
  const late = [...LOG, at('11:01', '  3cf1224 parses'), at('11:02', '  pushed 3cf1224 to main')]
  const t = await shipping(io(), late, '', { version: 'v1.80.1' }, { sha: '3cf1224abc', secs: 3600 })
  expect((await flight(io(), late, input({ ship: t })))?.stages[3]).toMatchObject({ name: 'Release', stuck: true })
})

test("not stuck while it waits on purpose: the other runner's turn at the ship lock, a fix session while paused", async () => {
  const late = [...LOG, at('11:01', '  3cf1224 parses'), at('11:02', '  pushed 3cf1224 to main')]
  const t = await shipping(io(), late, '', null, { sha: '3cf1224abc', secs: 3600 })
  expect((await flight(io(), late, input({ ship: t, theirLock: true })))?.stages.some((x) => x.stuck)).toBe(false)
  const fixing = [...LOG, at('09:00', '  3cf1224 does not parse: a.py')]
  const f = await shipping(io(), fixing, '', null, { sha: '3cf1224abc', secs: 4 * 3600 })
  expect((await flight(io(), fixing, input({ ship: f })))?.stages[1]?.stuck).toBe(true)
  expect((await flight(io(), fixing, input({ ship: f, held: true })))?.stages[1]?.stuck).toBeUndefined()
})

test("a fix session after test_docs failed is the Check at the fix's usual time, not a stuck Push", async () => {
  const fixing = [...LOG, at('11:50', '  3cf1224 parses (the tests job tests its release)'),
    at('11:50', '  3cf1224 fails test_docs')]
  const s = await shipping(io(), fixing, '', null, { sha: '3cf1224abc', secs: 600 })
  const stages = (await flight(io(), fixing, input({ ship: s })))?.stages
  expect(stages?.some((x) => x.stuck)).toBe(false)
  expect(stages?.[1]).toMatchObject({ name: 'Check', state: 'failed', detail: 'fails test_docs' })
})

test("a ship 15 min into its changed files' tests, usually 20, is not stuck; its Push is timed from their end", async () => {
  const earlier = [at('08:00', "  aaaaaaa runs its changed files' tests: x"), at('08:20', "  aaaaaaa passes its changed files' tests (x)"),
    at('08:22', '  pushed aaaaaaa to main')]
  const lines = [...earlier, at('11:45', '  3cf1224 parses'), at('11:45', "  3cf1224 runs its changed files' tests: x y")]
  const u = usuals(lines)
  expect(u.Tests).toBe(20)
  expect(u.Push).toBe(2)                              // from the tests' end, not from "parses"
  const r = shipStage(lines, new Date(2026, 9, 7, 11, 40), u)
  expect(r).toMatchObject({ stage: 'Tests', usual: 20 })
  expect(stuck(NOW, r!.since, null, r!.usual)).toBe(false)
  const done = [...lines, at('11:58', "  3cf1224 passes its changed files' tests (x y)")]
  expect(shipStage(done, new Date(2026, 9, 7, 11, 40), u)).toMatchObject({ stage: 'Push', usual: 2 })
  const failed = [...lines, at('11:58', "  3cf1224 fails its changed files' tests: x")]
  expect(shipStage(failed, new Date(2026, 9, 7, 11, 40), u)).toMatchObject({ stage: 'Check', session: 'fix' })
})

test('the wait for the three systems is a Check of its own length; a failure there is a fix session', () => {
  const u = usuals([])
  const start = new Date(2026, 9, 7, 11, 0)
  const lines = [at('11:10', '  3cf1224 passes cargo'), at('11:11', '  3cf1224 runs on the three systems')]
  expect(shipStage(lines, start, u)).toMatchObject({ stage: 'Check', usual: 70 })
  const red = [...lines, at('11:40', '  3cf1224 fails on windows')]
  expect(shipStage(red, start, u)).toMatchObject({ stage: 'Check', session: 'fix' })
  const green = [...lines, at('11:40', '  3cf1224 on windows, linux, macos: green')]
  expect(shipStage(green, start, u)).toMatchObject({ stage: 'Push' })
})

test('once the watchdog gave up on it, the stuck stage says so', async () => {
  const s = await shipping(io(), LOG, '', null, { sha: '3cf1224abc', secs: 4 * 3600 })
  expect((await flight(io(), LOG, input({ ship: s, gaveUp: true })))?.stages[1]?.detail)
    .toBe('(usually under 1 min) · the watchdog gave up')
  const said = (words: string) => [at('11:00', `watchdog: the bug runner Check stuck 3 h (usually under 1 min): ${words}`)]
  expect([gaveUp(said('left for the maintainer (the 4th in 12 h)'), 'the bug runner'),
    gaveUp(said('a doctor session is on it'), 'the bug runner'), gaveUp([], 'the runner')]).toEqual([true, false, false])
})

test('a build past three times its usual time is stuck, not while the sessions are held nor the Mac slept', async () => {
  const b: Building = { item: 'Fix the hang.', minutes: 130, seconds: 7800, note: '', label: 'build', cost: 1, expected: 30 }
  const log = [at('09:50', 'start: Fix the hang.')]
  expect((await flight(io(), log, input({ building: b })))?.stages[0]).toMatchObject({ stuck: true, unit: '2 h 10 min',
    detail: '(usually 30 min) · the watchdog is on it' })
  expect((await flight(io(), log, input({ building: b, held: true })))?.stages[0]?.stuck).toBeUndefined()
  const asleep = [{ at: new Date(2026, 9, 7, 9, 55).getTime() / 1000, slept: 0 }, { at: NOW.getTime() / 1000, slept: 6000 }]
  expect((await flight(io(), log, input({ building: b, asleep })))?.stages[0]?.stuck).toBeUndefined()   // 100 min asleep
  const longer = [at('08:00', 'start: Fix the hang.')]                          // 4 h, 100 min of them asleep: stuck awake
  expect((await flight(io(), longer, input({ building: b, asleep })))?.stages[0]).toMatchObject({ stuck: true, unit: '2 h 20 min' })
})

test("the watchdog's unstuck line, for an hour; times in hours and minutes", () => {
  const log = [at('11:31', 'watchdog: the bug runner Check unstuck (it ran 4 h): ended the hung parse check')]
  expect(unstuck(log, 'the bug runner', NOW)).toBe('unstuck at 11:31 (Check ran 4 h)')
  expect(unstuck(log, 'the runner', NOW)).toBe('')
  expect(unstuck(log, 'the bug runner', new Date(2026, 9, 7, 12, 40))).toBe('')
  expect([hoursMinutes(232), hoursMinutes(240), hoursMinutes(9.6), usually(0.4), usually(4)])
    .toEqual(['3 h 52 min', '4 h', '9 min', 'usually under 1 min', 'usually 4 min'])
})

test('a lane past its time is stuck, unless the runners hold for a ticket session that waits for the Mac', () => {
  const health = LANES.find((l) => l.key === 'health')!
  const check = { pid: '700', ppid: '1', secs: 3600, command: 'node --no-warnings /t/runner/ts/cli.mjs health-check' }   // runs for an hour
  const seen = { log: [], own: {}, table: [check], held: false, now: NOW, pid: '', lock: '', asleep: [] }
  const look = (yields?: boolean) => lookOf(health, { ...seen, yields }, () => new Set(['700']), () => '')
  expect(stuckIn(health, look())?.stage).toBe('health check')
  expect(stuckIn(health, look(false))?.stage).toBe('health check')
  expect(stuckIn(health, look(true))).toBeNull()
})
