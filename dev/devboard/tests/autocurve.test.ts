// Auto's curve and the pause curve (curve.ts, gate.ts, gatepause.ts; the maintainer, 2026-10-20:
// "starting slow ... and then gradually becoming parallel with the calendar line", "from Fri 17:00 (configurable) all
// the usage can be taken by build"): the builds' line from 0 to where they are free, and the pause line's room early in the
// week. The week chart, its plan and the zig-zag are the window's now (board-window/src/budget.rs, zigzag.rs).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { buildsY, firstX, freeX, shapeOf } from '../hooks/curve.ts'
import { allowedOf, gateOf, ownLine, roomAt, goOn, pauseAt } from '../hooks/gate.ts'
import type { Usage } from '../hooks/model.ts'
import { dayHm } from '../hooks/reader/clock.ts'
import { FLAT, SHIPPING } from './fixtures.ts'

const LINE = { from: '2026-10-05T08:00:00', to: '2026-10-12T08:00:00', now: '2026-10-06T12:00:00' }   // Tue 12:00, 28 h in
const START = new Date(2026, 9, 5, 8, 0).getTime()
const x = (hours: number) => (hours * 100) / 168
const round = (n: number, digits = 2) => Math.round(n * 10 ** digits) / 10 ** digits
const auto = (used: number, more: Partial<Usage> = {}): Usage => ({ ...SHIPPING.usage!, week: 12, calendar: 16.7, pace: 'on pace', gate_points: 5,
  gate_on: true, gate_mode: 'auto', gate_builds: used, pace_line: LINE, ...more })

test("auto's line: 0 at the start, the calendar less 5 % a day on, 100 % from Fri 17:00; its number now", () => {
  const u = auto(8)
  const l = ownLine(u)!
  const sh = shapeOf(u)
  expect(round(l.free!)).toBe(round(x(105)))                                  // Fri 17:00 of this week
  expect([round(lineOf(l, 0), 1), round(lineOf(l, x(48))), round(lineOf(l, x(105)))]).toEqual([0, round(x(48) - 5), 100])
  expect(round(allowedOf(u)!)).toBe(round(buildsY(sh, 0, x(28), l.free!)))    // Tue 12:00: the calendar 16.7 less 5
  expect(round(allowedOf(u)!, 1)).toBe(11.7)
})

const lineOf = (l: NonNullable<ReturnType<typeof ownLine>>, at: number) => l.at!(at)

test('the curve moves with its numbers: a start of 10 % a day, a gap of 2, free from Sat 09:00', () => {
  const u = auto(8, { gate_start: 10, gate_under: 2, gate_corner: 0, gate_free_day: 6, gate_free_hour: 9 })
  const l = ownLine(u)!
  expect(round(l.free!)).toBe(round(x(121)))                                          // Sat 09:00
  expect(round(lineOf(l, x(48)))).toBe(round(x(48) - 2))
  expect(round(lineOf(l, x(1)), 1)).toBe(round(shapeOf(u).start * 7 * x(1) / 100, 1))   // 10 % a day at first (a sharp corner: no rounding on it)
  expect(gateOf(auto(8, { gate_free_day: 2, gate_free_hour: 9 })).waits).toBe(false)
})

test('the pause line starts at 0: a week early on waits where the flat 5 points would not; the go-on time follows the curve', () => {
  const week1h = (used: number, more: Partial<Usage> = {}): Usage => ({ ...SHIPPING.usage!, week: used, calendar: 0.6, pace: round(used - 0.6, 1) + ' % ahead',
    gate_points: 5, gate_gap: 0, gate_resume: false, gate_on: true, gate_mode: 'calendar', pace_line: { ...LINE, now: '2026-10-05T09:00:00' }, ...more })
  expect([gateOf(week1h(1)).waits, gateOf(week1h(2)).waits, gateOf(week1h(2, FLAT)).waits]).toEqual([false, true, false])   // 1.18 %, 5.6 %
  expect(round(pauseAt(week1h(1), 0)!, 2)).toBe(1.18)                                  // twice the calendar, less the corner
  expect(round(pauseAt(week1h(1), 23 * 60)!, 1)).toBe(round(x(24) + 5, 1))              // a day in: the calendar plus 5
  const at = goOn(week1h(1), 10)!
  expect(dayHm(at)).toBe('Mon 17:10')                                                    // the curve reaches 10 % at 9.2 h: the flat line did at 8.4 h
  expect(round((roomAt(week1h(1), 10)! - START) / 3600000, 1)).toBe(9.2)
  expect(dayHm(goOn(week1h(1, FLAT), 10)!)).toBe('Mon 16:20')
})

test('behind the calendar the board and usage.py agree: a week under a pause line that is under the calendar waits for nothing', () => {
  const u = (used: number, calendar: number): Usage => ({ ...SHIPPING.usage!, week: used, calendar, gate_points: 0, gate_gap: 0, gate_resume: false,
    gate_on: true, gate_mode: 'calendar', pace: used >= calendar ? round(used - calendar, 1) + ' % ahead' : round(calendar - used, 1) + ' % to spare',
    pace_line: { ...LINE, now: '2026-10-05T11:00:00' } })
  expect([gateOf(u(1, 2)).waits, gateOf(u(2, 2)).waits, gateOf(u(5, 2)).waits]).toEqual([false, true, true])   // the line at 1.87 % with 0 points
})
