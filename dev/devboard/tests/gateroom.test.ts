// The usage gate's room (hooks/gateroom.ts): a build starts only when its top, the builds running counted, fits under
// the pause line. What a runner hands usage.py --gate: its next item's cost (its size's usual when its kind has none)
// and what the builds running in the other runners still spend, their claims too, in % of the week; the board's pause
// line the same.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { cuts } from '../hooks/forecast.ts'
import { fits, gateRoom, stillSpends, type Claims } from '../hooks/gateroom.ts'
import type { Built } from '../hooks/reader/buildcosts.ts'
import { price } from '../hooks/reader/expected.ts'
import type { BoardData, QueueItem, Usage } from '../hooks/model.ts'
import { DEFAULT, shown } from '../hooks/settings.ts'
import { FLAT } from './fixtures.ts'

const q = (title: string, size: string, kind: string, building = false): QueueItem => ({ n: 1, title, size, kind, building })
const built = (units: number, size: string, kind: string): Built => ({ units, size, kind })
// An S bug costs 1 M units, an S of any kind 3 (1, 3, 3), an M feature 6; 1 % of the week is 10 M units
const BUILDS = [built(1, 'S', 'bug'), built(3, 'S', 'feature'), built(3, 'S', 'feature'), built(6, 'M', 'feature')]

// The feature runner builds an S bug (0.5 of its 1 spent), then an M feature; the bug runner has an S bug next; the
// tools runner an S polish (no S polish built yet)
function three(builds = BUILDS): BoardData {
  const d = {
    building: { cost: 0.5 }, queue: { next: [q('a', 'S', 'bug', true), q('b', 'M', 'feature')] },
    bugs: { queue: { next: [q('x', 'S', 'bug')] } },
    tools: { queue: { next: [q('t', 'S', 'polish')] }, flight: null },
    usage: { week_unit: 10 },
  } as unknown as BoardData
  price(d, builds)
  return d
}

const NOW = new Date('2026-10-13T02:00:00Z')
const args = (d: BoardData, lane: 'queue' | 'bugs' | 'tools', claims: Claims = {}) => gateRoom(d, lane, claims, NOW).args

test("a runner hands the gate its next build's cost and what the other runners' builds still spend, in % of the week", () => {
  const d = three()
  expect(args(d, 'bugs')).toEqual(['--cost', '0.1', '--running', '0.05'])   // x: 1; a: 1 less 0.5 spent
  expect(args(d, 'queue')).toEqual(['--cost', '0.6', '--running', '0'])      // its own build is not counted
  expect(gateRoom({ ...d, usage: { ...d.usage!, week_unit: undefined } }, 'bugs', {}, NOW)).toEqual({ args: [], claim: null })
  expect(gateRoom(d, 'bugs', {}, NOW).claim).toEqual({ title: 'x', cost: 1, at: NOW.toISOString() })   // left when it goes
})

test("a runner on Antigravity adds nothing to the others' --running, its claim nothing either; only while it runs", () => {
  const d = three()
  d.bugs = { queue: { next: [q('x', 'S', 'bug', true)] } } as BoardData['bugs']          // the bug runner builds x
  price(d, BUILDS)
  const onAgy = { ...d, antigravity_on: true, settings: { ...shown(d), bugs: { ...DEFAULT, source: 'antigravity' as const } } }
  expect(args(d, 'tools')).toEqual(['--cost', '0.3', '--running', '0.15'])                // a: 0.05, x: 0.1 (two builds)
  expect(args(onAgy, 'tools')).toEqual(['--cost', '0.3', '--running', '0.05'])            // x is Antigravity's: only a
  expect(args({ ...onAgy, antigravity_on: false }, 'tools')).toEqual(args(d, 'tools'))     // the switch is off
  const rest = Math.round(NOW.getTime() / 1000)
  expect(args({ ...onAgy, antigravity_until: rest + 600 }, 'tools')).toEqual(args(d, 'tools'))   // a wait ahead
  expect(args({ ...onAgy, antigravity_until: rest - 600 }, 'tools')).toEqual(args(onAgy, 'tools'))   // it passed
})

test("a missing cost uses its size's usual; with no build to go by at all, none", () => {
  expect(args(three(), 'tools')).toEqual(['--cost', '0.3', '--running', '0.05'])   // no S polish: the S builds' 3
  expect(args(three([]), 'tools')).toEqual(['--cost', '0', '--running', '0'])
})

test("another runner's claim counts until its item builds or leaves its list, at most an hour", () => {
  const d = three()
  const claim = (title: string, minutes: number) => ({ title, cost: 1, at: new Date(NOW.getTime() - minutes * 60000).toISOString() })
  expect(args(d, 'tools', { bugs: claim('x', 5) })).toEqual(['--cost', '0.3', '--running', '0.15'])   // x not started yet
  expect(args(d, 'tools', { bugs: claim('gone', 5) })).toEqual(['--cost', '0.3', '--running', '0.05'])   // no longer listed
  expect(args(d, 'tools', { bugs: claim('x', 61) })).toEqual(['--cost', '0.3', '--running', '0.05'])     // too old
  expect(args(d, 'tools', { queue: claim('a', 5) })).toEqual(['--cost', '0.3', '--running', '0.05'])     // a builds: counted once
  expect(args(d, 'bugs', { bugs: claim('x', 5) })).toEqual(['--cost', '0.1', '--running', '0.05'])       // its own: not counted
})

test('a build in flight still spends its cost less what it spent, past it a quarter more; a top at the line fits', () => {
  const a = q('a', 'S', 'bug', true)
  expect([stillSpends({ ...a, cost: 4, spent: 1 }), stillSpends({ ...a, cost: 4, spent: 9 }), stillSpends(a)]).toEqual([3, 1, 0])
  expect([fits(1, 2, 3), fits(1, 2.5, 3)]).toEqual([true, false])
})

// The week Mon 5 Oct 08:00 to Mon 12 Oct 08:00 read Tue 6 Oct 00:48: the calendar at 10 %, 1 % of it 1 h 40.8 min
const LINE = { from: '2026-10-05T08:00:00', to: '2026-10-12T08:00:00', now: '2026-10-06T00:48:00' }
const AT_LINE: Usage = { window: 0, window_resets: '03:50', week: 9.7, week_resets: 'Mon 12 08:00', calendar: 10, pace: '',
  gate_points: 0, gate_on: true, pace_line: LINE, week_unit: 10, ...FLAT }   // 0.3 % under the line: room for one 0.2 % build

test('three runners at the line, each with a 0.2 % build: one starts, the others wait, each with its own time', () => {
  const each = (title: string) => [{ ...q(title, 'S', 'bug'), cost: 2 }]
  const found = cuts({ queue: each('a'), bugs: each('x'), tools: each('t') }, AT_LINE)
  expect(found.queue).toEqual([])                                             // its top at 9.9 %: it fits
  expect(found.bugs).toEqual([{ at: 0, faint: 'week', gate: true, words: 'builds pause here · go on ≈ Tue 01:00' }])   // 10.1 %: 00:58
  expect(found.tools).toEqual([{ at: 0, faint: 'week', gate: true, words: 'builds pause here · go on ≈ Tue 01:20' }])  // 10.3 %: 01:18
  expect(cuts({ queue: each('a'), bugs: each('x'), tools: each('t') }, { ...AT_LINE, gate_free: true })).toEqual(
    { queue: [], bugs: [], tools: [] })                                      // the week's last 12 h: everything starts
})
