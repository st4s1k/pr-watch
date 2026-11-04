// A stage stuck and the ship that runs (reader/hang.ts, stuckstage.ts, shipping.ts): a ship process with no log line
// shows its Check running since it started, never an older ship's; a Check at 4 h is stuck, amber with its usual time
// and the watchdog (on it, or gave up); a Release within its usual time is not, nor one waiting for its turn at the
// ship lock, nor a fix session while paused; a build past three times its usual, not when the Mac slept most of it,
// its time awake when it did; the watchdog's "unstuck" line for an hour. Made-up lines and git answers only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Building } from '../hooks/model.ts'
import { gaveUp, hoursMinutes, shipStage, stuck, usually, usuals } from '../hooks/reader/hang.ts'
import { lifeOf, lookOf, stuckIn, type Look } from '../hooks/reader/lanehang.ts'
import { shipping } from '../hooks/reader/shipping.ts'
import { LANES } from '../hooks/reader/watchlanes.ts'
import { at, fakeIo } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const io = () => fakeIo({ now: NOW, runs: (argv) => (argv.includes('--format=%s') ? 'Fix the hang. Its story.' : '') })

// The last ship d0828dd (its Release failed), then 3cf1224 built at 07:59
const LOG = [at('07:00', 'start: Old bug.'), at('07:10', '  build session: READY d0828dd1 Old bug.'),
  at('07:10', '  d0828dd parses (the tests job tests its release)'), at('07:11', '  pushed d0828dd to main'),
  at('07:12', '  release v1.80.0 failed (see x)'), at('07:50', 'start: Fix the hang.'),
  at('07:59', '  build session: READY 3cf1224abc Fix the hang. · 2.00 M units since 2026-10-07T05:50:00Z (90 replies)')]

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

test('times in hours and minutes', () => {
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


test('a second fix session, after the first ended with no result line, is a fix session, not stuck at 10 min', () => {
  const u = usuals([])
  const start = new Date(2026, 9, 7, 11, 0)
  const lines = [at('11:00', '  3cf1224 fails cargo'), at('11:03', '  fix session: no result line (x)'),
    at('11:03', '  the fix session did not finish: one more, on Opus, high')]
  const r = shipStage(lines, start, u)
  expect(r).toMatchObject({ stage: 'Check', usual: u.Fix, session: 'fix' })
  expect(stuck(new Date(2026, 9, 7, 11, 13), r!.since, null, r!.usual)).toBe(false)
})

test('"runs cargo" starts the Check, not a longer Push', () => {
  const lines = [at('04:14', '  216f2fa parses'), at('04:14', '  216f2fa runs cargo')]
  expect(shipStage(lines, new Date(2026, 9, 7, 4, 10), usuals(lines))).toMatchObject({ stage: 'Check' })
})

test("a ship's cargo run is timed by the last cargo runs; a new process in the lane's tree is life, none is stuck", () => {
  const lines = [at('17:10', '  aaaaaaa runs cargo'), at('17:37', '  aaaaaaa passes cargo'), at('19:41', '  bbbbbbb runs cargo'),
    at('19:44', "  waits for the tools runner's devboard window tests (since 19:39)")]
  const u = usuals(lines)
  expect(u.Cargo).toBe(27)
  const r = shipStage(lines, new Date(2026, 9, 7, 19, 39), u)!
  expect(r).toMatchObject({ stage: 'Check', usual: 27 })
  const s = { stage: r.stage, since: r.since, usual: r.usual, sha: '', id: '1', step: null }
  const look = (now: Date, born: Date | null) => ({ lines, now, born, asleep: [] }) as unknown as Look
  const at1959 = look(new Date(2026, 9, 7, 19, 59), new Date(2026, 9, 7, 19, 58))
  expect(stuck(at1959.now, s.since, lifeOf(s, at1959), s.usual)).toBe(false)
  const late = look(new Date(2026, 9, 7, 21, 5), null)           // 3 x 27 min = 81 min since the last line (19:44)
  expect(stuck(late.now, s.since, lifeOf(s, late), s.usual)).toBe(true)
})
