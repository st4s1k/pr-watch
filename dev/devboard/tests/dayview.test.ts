// The Usage card's Day view (specs/usage-day-accepted.png): "Week ▾" picks the week or the day in Ghostty only; the
// day's window across the reset's hour, its height to 10 %, the zig-zag at this week's usual pace and where it first
// meets the pause line (100 % with the gate off), the hours every 3 h with that time in place of the hour it covers, the line's wordings, its
// pixels (no zig-zag over the pause line), and the pick kept across a reload.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { dayOf, dayWindow, HOUR, type Day } from '../hooks/dayview.ts'
import { climbRate } from '../hooks/zigzag.ts'
import type { BoardData, Usage, WeekSeries } from '../hooks/model.ts'
import type {  } from '../hooks/text.ts'
import { FLAT, SHIPPING } from './fixtures.ts'
const START = new Date(2026, 9, 12, 7, 59)                        // the week resets Monday 07:59
const EIGHT = START.getTime() + 60000                             // Monday 08:00, the week's first day
const DAY_MS = 24 * 3600 * 1000
const x = (hours: number) => hours * HOUR
// Six hours in (13:59): 10 % used, 1 % three hours before; the gate on at 25 points from 0 %
const series = (used: number[]): WeekSeries =>
  ({ points: used.map((y, k) => [x(k), y]), from: 0, opens: x(156), days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], start: START.toISOString() })
// The resume line off: after the pause the zig-zag rides the pause line (its wait and go-on: the test of its own)
const WEEK: Usage = { ...SHIPPING.usage!, ...FLAT, week: 10, calendar: 4, pace: '6 % ahead', gate_points: 25, gate_on: true, gate_resume: false,
  series: series([0, 0, 0, 1, 4, 7, 10]) }
const dayFor = (u: Usage) => sure(dayOf(u.series!, u))
const hm = (ms: number) => new Date(ms).toTimeString().slice(0, 5)
const near = (a: number, b: number) => Math.abs(a - b) < 1e-9
const within = (a: number, b: number, by: number) => Math.abs(a - b) < by

function sure<T>(v: T | null | undefined): T {
  if (v == null) throw new Error('missing')
  return v
}

test("the day's window: from the reset's hour to the same hour next day, the week's first and last days at its ends", () => {
  const start = START.getTime()
  const day = (hours: number) => dayWindow(start, x(hours))
  expect(hm(day(0.01).start)).toBe('08:00')                                        // 07:59:36: the first day
  expect([day(5).start, day(24).start, day(24.05).start]).toEqual([EIGHT, EIGHT, EIGHT + DAY_MS])   // Tue 07:59 still Monday's
  expect(day(167.99).start).toBe(EIGHT + 6 * DAY_MS)                               // the last minute: Sunday's day
  const d = day(13)
  expect([near(d.to - d.from, 24 * HOUR), near(d.from, x(1 / 60))]).toEqual([true, true])
})

test("its height: from 0 at the day's first hour up to the day's use or today's zig-zag, whichever is higher; every height less the week used then", () => {
  const d = dayFor(WEEK)                                                           // Monday: nothing used at 08:00
  expect([d.low, d.base, d.used[0], d.high]).toEqual([0, 0, [d.from, 0], d.zig.at(-1)![1]])   // the zig-zag rides the pause line to the day's end: 39 %
  expect(within(d.high, 39.3, 0.05)).toBe(true)
  const later = { ...WEEK, series: series([...Array(30).fill(0).map((_, k) => 12 + k * 0.3), 21.5]) }
  const t = dayFor(later)                                                          // Tuesday: 12 + 7.2 at 08:00
  expect([t.low, t.used[0]![1], within(t.base, 19.2, 0.05), within(t.used.at(-1)![1], 2.3, 0.05)]).toEqual([0, 0, true, true])
  expect(near(t.high, Math.max(...t.zig.map(([, y]) => y)))).toBe(true)            // the zig-zag's top, 7.7: the pause line's 27 less the 19.2 used
  expect(within(t.calendar[1][1], t.to - t.base, 1e-9)).toBe(true)                 // the calendar and the lines take it off too
  expect(within(dayFor({ ...WEEK, gate_on: false }).high, 64, 0.5)).toBe(true)     // the gate off: up to the pace at its end, 64 %
  expect(dayFor({ ...WEEK, series: series([0, 0, 0, 0, 0, 0, 0]) }).high).toBeGreaterThanOrEqual(1)   // at least 1 %
})

test("in the gate's own modes, no pause line: the height up to the day's use or the highest of the zig-zag, from 0", () => {
  const later = { ...WEEK, gate_mode: 'auto' as const, series: series([...Array(30).fill(0).map((_, k) => 20 + k * 0.2), 26]) }
  const d = dayFor(later)                                                          // Tuesday: 20 to 26 %, 1 % an hour on
  const top = Math.max(...[...d.used, ...d.zig].map(([, y]) => y))
  expect([d.line, !!d.builds, d.low, d.used[0]![1]]).toEqual([null, true, 0, 0])   // the builds' curve from 0 among them
  expect(near(d.high, top)).toBe(true)
  expect(d.high).toBeLessThan(90)
})

test("the zig-zag at this week's usual pace meets the pause line at about 21:40; with the gate off it runs to 100 %", () => {
  expect(near(climbRate(WEEK.series!)!, 3)).toBe(true)                             // its hours with use: 1, 3, 3, 3 % an hour
  const d = dayFor(WEEK)
  expect([d.pause, d.over, hm(sure(d.at))]).toEqual([true, false, '21:40'])        // 7.7 h after 13:59, to 10 min
  expect([d.zig[1], d.zig.at(-1)![0]]).toEqual([d.cross, d.to])                     // its first turn, then on to the day's end
  const fast = dayFor({ ...WEEK, gate_on: false, series: series([0, 0, 0, 40, 50, 60, 70]) })
  expect([fast.pause, hm(sure(fast.at))]).toEqual([false, '17:00'])                // 10 % an hour: 100 % three hours on
  const slow = dayFor({ ...WEEK, series: series([0, 0, 0, 9.7, 9.8, 9.9, 10]) })
  expect([slow.cross, slow.at, slow.zig.at(-1)![0]]).toEqual([null, null, slow.to])   // the pace never reaches the line
  expect(dayFor({ ...WEEK, series: series([0, 0, 0, 10, 20, 25, 30]) }).over).toBe(true)
  expect(dayOf({ ...WEEK.series!, start: undefined }, WEEK)).toBeNull()            // a series from before the start was said
})

test("the week's tenths move the meeting time: 37.4 % meets the line 20 to 40 min before 37.0 %, each on a 10 min step", () => {
  // Wed 16:59 (57 h in), the gate at 5 points: the line near 39 %; 32.5 % in the first hour, then idle, then 1.5 % an
  // hour in the last 3 h (the usual pace: the median of the hours with use), as usage.py scales it
  const used = (week: number) => Array.from({ length: 58 }, (_, k) => (k === 0 ? 0 : k <= 54 ? 32.5 : 32.5 + 1.5 * (k - 54)) * (week / 37))
  const [whole, tenths] = [37, 37.4].map((week) => sure(dayFor({ ...WEEK, gate_points: 5, series: series(used(week)) }).at))
  const minutes = (whole! - tenths!) / 60000
  expect([minutes >= 20 && minutes <= 40, whole! % (10 * 60000), tenths! % (10 * 60000)]).toEqual([true, 0, 0])
})

const DATA: BoardData = { ...SHIPPING, usage: WEEK }
