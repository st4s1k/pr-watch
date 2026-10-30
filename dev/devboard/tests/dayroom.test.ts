// The gate's room on the Usage card's Day chart (hooks/dayroom.ts, the mockup gate-room.png): at now, on the dot, what
// the builds running still spend, then the next build's cost on top; green under the pause line, red over it with a
// dotted line to a ring where builds go on, that time in the hour row and the words under the chart; at true size on
// the chart's scale; no bar with the gate off or no next build.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { nextBuild, roomOf, type Room } from '../hooks/dayroom.ts'
import { dayOf, HOUR, type Day } from '../hooks/dayview.ts'
import type { BoardData, QueueItem, Usage, WeekSeries } from '../hooks/model.ts'
import type {  } from '../hooks/text.ts'
import { BUGS_IDLE, FLAT, SHIPPING } from './fixtures.ts'
const START = new Date(2026, 9, 12, 7, 59)                        // the week resets Monday 07:59
const H = 3600 * 1000
const x = (hours: number) => hours * HOUR
const iso = (hours: number) => new Date(START.getTime() + hours * H).toISOString()
// Six hours in (13:59): 10 % used; the gate on at 25 points, so builds pause at 28.6 % now; 10 M units in 1 %
const SERIES: WeekSeries =
  { points: [0, 0, 0, 1, 4, 7, 10].map((y, k) => [x(k), y]), from: 0, opens: x(156), days: ['Mon'], start: START.toISOString() }
const WEEK: Usage = { ...SHIPPING.usage!, ...FLAT, week: 10, calendar: 4, pace: '6 % ahead', gate_points: 25, gate_on: true, gate_gap: 0, gate_resume: false,
  week_unit: 10, pace_line: { from: iso(0), to: iso(168), now: iso(6) }, series: SERIES }

const q = (title: string, cost: number, building = false, spent = 0): QueueItem =>
  ({ n: 1, title, size: 'S', kind: 'bug', building, cost, ...(building ? { spent } : {}) })
// The runner builds `a` (30 M units, 10 spent: 2 % still), then `b` (5 %); the bug runner waits with `x`
function world(next = 70, u: Partial<Usage> = {}): BoardData {
  return { ...SHIPPING, usage: { ...WEEK, ...u }, queue: { ...SHIPPING.queue!, next: [q('a', 30, true, 10), q('b', 50)], count: 2 },
    bugs: { ...BUGS_IDLE, queue: { ...BUGS_IDLE.queue!, next: [q('x', next)], count: 1 } } }
}
const roomFor = (d: BoardData) => sure(roomOf(d))
const dayFor = (room: Room | null): Day => sure(dayOf(SERIES, WEEK, room))
const near = (a: number, b: number) => Math.abs(a - b) < 1e-9
const hm = (ms: number) => new Date(ms).toTimeString().slice(0, 5)

function sure<T>(v: T | null | undefined): T {
  if (v == null) throw new Error('missing')
  return v
}

test("the room's figures: the builds running, the next build's cost, in % of the week, as the runners' gate counts them", () => {
  const r = roomFor(world())
  expect([near(r.running, 2), near(r.cost, 7), r.fits, r.at]).toEqual([true, true, true, null])   // 10 + 2 + 7 under 28.6
  const stopped = world()
  const off = { ...stopped, bugs: { ...stopped.bugs!, runner: { ...stopped.bugs!.runner, running: false } } }
  expect(near(roomFor(off).cost, 5)).toBe(true)                    // the bug runner off: the runner's next, b
  const agy = { ...world(), settings: { bugs: { source: 'antigravity' } }, antigravity_on: true } as unknown as BoardData
  expect(near(roomFor(agy).cost, 5)).toBe(true)                    // the bug runner on Antigravity takes no turn: b
  const building = { ...agy, bugs: { ...agy.bugs!, queue: { ...agy.bugs!.queue!, next: [q('x', 50, true, 0)] } } }
  expect(near(roomFor(building).running, 2)).toBe(true)            // its build in flight adds nothing: only a's 2 %
  expect(roomOf(world(70, { gate_on: false }))).toBeNull()         // the gate off: no bar
  expect(roomOf(world(70, { gate_resume: true }))).toBeNull()      // the resume line on: no cost counted, no bar
  expect(roomOf({ ...off, queue: { ...off.queue!, next: [q('a', 30, true, 10)], count: 1 } })).toBeNull()   // no next build
  expect(roomOf(world(70, { week_unit: undefined }))).toBeNull()   // the week's unit not known
  expect(roomOf(world(70, { gate_free: true }))).toBeNull()        // the week's last 12 h: no pause
  const last = (y: number) => ({ series: { ...SERIES, points: [...SERIES.points.slice(0, -1), [x(6), y] as [number, number]] } })
  expect([roomFor(world(163, last(10))).fits, roomFor(world(163, last(10.5))).fits]).toEqual([true, false])   // the card's 10 %
})

test('the next build: a waiting runner first, else the first waiting item in the runners\' order', () => {
  const lists = { queue: [q('a', 1, true), q('b', 1)], bugs: [q('x', 1)], tools: [q('t', 1)] }
  expect(nextBuild(lists)?.title).toBe('x')
  expect(nextBuild({ ...lists, bugs: [q('x', 1, true), q('y', 1)], tools: [] })?.title).toBe('b')
  expect(nextBuild({ queue: [q('a', 1, true)], bugs: [], tools: [] })).toBeNull()
})
