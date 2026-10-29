// The gate's budget mode on the board (budget.ts; the maintainer, 2026-10-14: "will builds still happen the whole week alongside
// with my own use?", then "A" of mockups/usage-builds-budget, 40 %): the builds' own line and use, when they go
// on, where the week runs out (you and PR Watch at this week's pace, the builds along their line); the card's rows, the
// gate in three (the setting, the state, the time); the chart's blue lines with no pause, resume, catch-up or zig-zag;
// the Bar view's words, only what the gate's rows do not say; the box that sets the budget and the dropdown that picks
// the mode; the queue's pause lines and the Day view's room by the line; one go-on time in every view (the next build's).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { allowedAt, budgetGoOn, budgetPlan, reachesAt, weekPath } from '../hooks/budget.ts'
import { roomOf, withNext } from '../hooks/dayroom.ts'
import { dayOf } from '../hooks/dayview.ts'
import { cuts } from '../hooks/forecast.ts'
import { allowedOf, gateJson, gateOf, gateParts, ownLine, todayOf } from '../hooks/gate.ts'
import type { BoardData, QueueItem, Usage, WeekSeries } from '../hooks/model.ts'
import { dayHm } from '../hooks/reader/clock.ts'
import { BUDGET, BUDGET_WEEK, BUGS_IDLE, FLAT, SHIPPING } from './fixtures.ts'
const B60 = BUDGET.usage!                                                        // the mockup's: a budget of 60 %
const B40: Usage = { ...B60, gate_budget: 40 }                                   // the one agreed
const near = (n: number | null | undefined) => (n == null ? n : Math.round(n * 100) / 100)
// The pace line of the week Mon 5 Oct 08:00 to Mon 12 Oct 08:00, read Tue 6 Oct 00:48: the calendar at 10 %
const LINE = { from: '2026-10-05T08:00:00', to: '2026-10-12T08:00:00', now: '2026-10-06T00:48:00' }
const item = (title: string, cost: number, more: Partial<QueueItem> = {}): QueueItem =>
  ({ n: 1, title, size: 'S', kind: 'bug', building: false, cost, ...more })

test("the queue's pause lines by the builds' line: room for the builds' own use, and when their line reaches them", () => {
  const u: Usage = { ...B40, week: 30, calendar: 10, gate_held: false, gate_builds: 2, series: undefined, gate_opens: 'Sun 20:00',
    pace_line: LINE, week_unit: 10, window_unit: undefined }                     // their line at 4 %: 2 % left, 20 M units
  expect([allowedAt(u, 0), dayHm(budgetGoOn(u, 5)!)]).toEqual([4, 'Tue 05:00'])   // 5 % of 40: 12.5 % of the week, 21 h in
  const lists = { queue: [item('a', 10), item('b', 15)], bugs: [item('x', 10)], tools: [] }
  const found = cuts(lists, u)                                                   // a, x fit (20 M); b's top at 35 M waits
  expect(found.queue).toEqual([{ at: 1, faint: 'week', gate: true, words: 'builds pause here · go on ≈ Tue 07:10' }])   // 2 + 3.5 % of 40: 23.1 h in
  expect(found.bugs).toEqual([])
  expect(cuts(lists, { ...u, gate_mode: 'whole', gate_on: false, gate_budget: undefined }).queue).toEqual([])   // the whole week: none
  expect(cuts(lists, { ...u, gate_budget: undefined, gate_points: 50, ...FLAT }).queue).toEqual([])   // the pause line's mode: far off
})

test("a rate is the builds' line from the day's start by the rate: its start point, slope and end; the plan and the room ride it", () => {
  const u: Usage = { ...B40, gate_budget: undefined, gate_mode: 'rate', gate_rate: 5, gate_rate_from: 2, gate_builds: 3, pace_line: LINE,
    series: undefined, gate_held: false }                                         // the day started Mon 08:00: x 0, their use then 2 %
  const l = ownLine(u)!
  expect([near(l.x0), l.y0, near(l.slope), near(l.end)]).toEqual([0, 2, 0.35, 14.29])           // 5 % a day is 0.35 per % of the week's time
  expect([near(allowedOf(u)), todayOf(u)]).toEqual([5.5, { own: 1, allowed: 3.5, from: 2 }])    // the week's 10 % in
  expect(allowedOf({ ...u, pace_line: undefined, gate_allowed: 3.5 })).toBe(5.5)                // no pace line read: usage.py's words
  const p = budgetPlan(WEEK, u)!
  expect(p.line[0]!.map(([x, y]) => [near(x), near(y)])).toEqual([[0, 2], [14.29, 7]])               // to the day's end, not the reset
  expect([reachesAt(u, 4), reachesAt(u, 8)].map((at) => dayHm(new Date(at!)))).toEqual(['Mon 17:36', 'Wed 08:00'])   // past the day's end: tomorrow's line
  // starts at their use (3 %), so the 5 % more a next build needs climb from there: 24 h at the slope
  expect(ownLine({ ...u, gate_rate_from: undefined })).toBeNull()                              // no use at the day's start said
  expect([allowedAt(u, 0), allowedAt(u, 8 * 60)].map(near)).toEqual([5.5, 7.17])          // 8 h on: the line goes on at its slope, past the day's end too
  expect(gateOf({ ...u, gate_builds: 7 }).waits).toBe(true)                                     // their use 7 % over the line's 5.5
})

// A week read Tue 6 Oct 00:48 (the calendar at 10 %, the builds' line at 4 % of their 40 %), the builds 5 % over it,
// one build running (1 %) and the next one 0.8 %: its room comes where their line reaches 6.8 %
const WEEK: WeekSeries = { points: [[0, 0], [5, 20], [10, 30]], from: 0, opens: 92.857, builds: [[0, 0], [5, 3], [10, 5]], prwatch: [[0, 0], [5, 1], [10, 2]],
  days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], start: '2026-10-05T08:00' }
