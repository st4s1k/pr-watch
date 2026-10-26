// Auto's curve and the pause curve on the board (curve.ts, gate.ts, gatepause.ts, budget.ts; the maintainer, 2026-10-20:
// "starting slow ... and then gradually becoming parallel with the calendar line", "from Fri 17:00 (configurable) all
// the usage can be taken by build"): the builds' line from 0 to where they are free, the plan along it, auto (daily)'s
// line in pieces, and the pause line's room early in the week.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { budgetPlan } from '../hooks/budget.ts'
import { buildsY, firstX, freeX, shapeOf } from '../hooks/curve.ts'
import { allowedOf, gateOf, ownLine, roomAt, goOn, pauseAt } from '../hooks/gate.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { dayHm } from '../hooks/reader/clock.ts'
import { rides, zigzag } from '../hooks/zigzag.ts'
import { pauseLine } from '../hooks/weekchart.ts'
import { FLAT, SHIPPING } from './fixtures.ts'

const LINE = { from: '2026-10-05T08:00:00', to: '2026-10-12T08:00:00', now: '2026-10-06T12:00:00' }   // Tue 12:00, 28 h in
const START = new Date(2026, 9, 5, 8, 0).getTime()
const x = (hours: number) => (hours * 100) / 168
const round = (n: number, digits = 2) => Math.round(n * 10 ** digits) / 10 ** digits
const week = (builds: [number, number][], now = 28): WeekSeries => ({ points: [[0, 0], [x(now), 12]], from: 0, opens: 92.86,
  days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], start: '2026-10-05T08:00:00', builds })
const auto = (used: number, more: Partial<Usage> = {}): Usage => ({ ...SHIPPING.usage!, week: 12, calendar: 16.7, pace: 'on pace', gate_points: 5,
  gate_on: true, gate_mode: 'auto', gate_builds: used, pace_line: LINE, series: week([[0, 0], [x(28), used]]), ...more })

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

test('the builds wait over the curve, not under it; the plan goes on where the curve reaches them', () => {
  expect([gateOf(auto(8)).waits, gateOf(auto(20)).waits]).toEqual([false, true])      // the line at 11.7 %
  const under = budgetPlan(auto(8).series!, auto(8))!
  expect([under.waits, under.back]).toEqual([false, null])
  const over = budgetPlan(auto(20).series!, auto(20))!
  expect(over.waits).toBe(true)
  expect([round(over.back![0], 1), over.back![1]]).toEqual([25, 20])                // the calendar less 5 reaches 20 at 25 %
  expect(round(over.share!, 6)).toBe(20)
})

test('the plan draws the curve in one path: from 0 to where they are free, up to 100 % there, on to the reset', () => {
  const u = auto(8)
  const [path] = budgetPlan(u.series!, u)!.line.map((p) => p)
  const free = freeX(shapeOf(u), new Date(2026, 9, 12, 8, 0).getTime())
  expect([round(path![0]![0]), round(path![0]![1], 1)]).toEqual([0, 0])
  const before = path!.filter(([px]) => px < free)
  expect(before.every(([px, py]) => Math.abs(py - buildsY(shapeOf(u), 0, px, free)) < 1e-9)).toBe(true)   // on the curve
  expect(path!.slice(-3).map(([px, py]) => [round(px), round(py)])).toEqual([[round(free), round(buildsY(shapeOf(u), 0, free - 1e-6, free))], [round(free), 100], [100, 100]])
  expect(before.length).toBeGreaterThan(100)                                          // a point every half of a percent
})

test('the curve moves with its numbers: a start of 10 % a day, a gap of 2, free from Sat 09:00', () => {
  const u = auto(8, { gate_start: 10, gate_under: 2, gate_corner: 0, gate_free_day: 6, gate_free_hour: 9 })
  const l = ownLine(u)!
  expect(round(l.free!)).toBe(round(x(121)))                                          // Sat 09:00
  expect(round(lineOf(l, x(48)))).toBe(round(x(48) - 2))
  expect(round(lineOf(l, x(1)), 1)).toBe(round(shapeOf(u).start * 7 * x(1) / 100, 1))   // 10 % a day at first (a sharp corner: no rounding on it)
  expect(gateOf(auto(8, { gate_free_day: 2, gate_free_hour: 9 })).waits).toBe(false)
})

test("auto (daily) draws a piece for each recalculation, each slope as it was used; the last is the day's line", () => {
  const pieces = [{ at: '2026-10-05T08:00:00', y0: 0, per_day: 1 }, { at: '2026-10-06T08:00:00', y0: 3, per_day: 2 },
    { at: '2026-10-06T12:00:00', y0: 5.2, per_day: 1.5 }]
  const u = auto(8, { gate_mode: 'auto-daily', gate_auto_rate: 1.5, gate_rate_from: 5.2, gate_pieces: pieces })
  const l = ownLine(u)!
  expect([round(l.x0), l.y0, round(l.slope, 3), round(l.end!)]).toEqual([round(x(28)), 5.2, 0.105, round(x(48))])   // the last piece, to Wed 08:00
  const drawn = budgetPlan(u.series!, u)!.line.map((p) => p.map(([px, py]) => [round(px), round(py)]))
  expect(drawn).toEqual([[[0, 0], [round(x(24)), 1]], [[round(x(24)), 3], [round(x(28)), round(3 + 0.14 * (x(28) - x(24)))]],
    [[round(x(28)), 5.2], [round(x(48)), round(5.2 + 0.105 * (x(48) - x(28)))]]])
  const none = budgetPlan(u.series!, { ...u, gate_pieces: undefined })!.line               // no pieces kept: the one line as before
  expect(none.length).toBe(1)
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

test('the zig-zag starts flat early in the week where the curve is under the week; not on the flat line', () => {
  const s: WeekSeries = { points: [[0, 0], [x(3), 4], [x(6), 8]], from: 0, opens: 92.86, days: [], start: '2026-10-05T08:00:00' }
  const u: Usage = { ...SHIPPING.usage!, week: 8, calendar: 3.6, pace: '4.4 % ahead', gate_points: 5, gate_gap: 5, gate_on: true, gate_mode: 'calendar' }
  expect([zigzag(s, u)!.waits, zigzag(s, { ...u, ...FLAT })!.waits]).toEqual([true, false])   // the line at 6.9 % against 8.6 %
  const back = zigzag(s, u)!.back!
  expect([round(back[1], 1), back[0] > x(6)]).toEqual([8, true])
  expect(round(firstX((t) => t >= 8, 0, 20)!, 1)).toBe(8)
})

test('behind the calendar the board and usage.py agree: a week under a pause line that is under the calendar waits for nothing', () => {
  const u = (used: number, calendar: number): Usage => ({ ...SHIPPING.usage!, week: used, calendar, gate_points: 0, gate_gap: 0, gate_resume: false,
    gate_on: true, gate_mode: 'calendar', pace: used >= calendar ? round(used - calendar, 1) + ' % ahead' : round(calendar - used, 1) + ' % to spare',
    pace_line: { ...LINE, now: '2026-10-05T11:00:00' } })
  expect([gateOf(u(1, 2)).waits, gateOf(u(2, 2)).waits, gateOf(u(5, 2)).waits]).toEqual([false, true, true])   // the line at 1.87 % with 0 points
})

test('the builds are free before the line starts (a refill on Saturday): the line is 100 % from its start, never a rise below it', () => {
  const u = auto(8, { pace_line: { from: '2026-10-10T10:00:00', to: LINE.to, now: '2026-10-10T12:00:00' }, series: { ...week([[0, 0]]), from: 72.6 } })
  const [path] = budgetPlan(u.series!, u)!.line
  expect([path![0]![0] > 72, path!.every(([, y]) => y === 100)]).toEqual([true, true])
})

test('auto (daily) holds to the reset like usage.py: in the last 12 h over its piece the builds wait, with a go-on point', () => {
  const late = { ...LINE, now: '2026-10-11T22:00:00' }
  const s = { ...week([[0, 0], [x(158), 40]], 158), opens: 92.86 }
  const u = auto(40, { gate_mode: 'auto-daily', pace_line: late, series: s, gate_auto_rate: 0.5, gate_rate_from: 30,
    gate_pieces: [{ at: '2026-10-11T08:00:00', y0: 30, per_day: 0.5 }] })
  expect(budgetPlan(s, u)!.waits).toBe(true)
})

test('on the curve the zig-zag rides it with points along it, each on the drawn pause line', () => {
  const s: WeekSeries = { points: [[0, 0], [x(3), 8], [x(6), 16]], from: 0, opens: 92.86, days: [], start: '2026-10-05T08:00:00' }
  const u: Usage = { ...SHIPPING.usage!, week: 16, calendar: 3.6, pace: '12.4 % ahead', gate_points: 21, gate_gap: 0, gate_resume: false, gate_on: true, gate_mode: 'calendar' }
  const z = zigzag(s, u)!
  const line = pauseLine(s, u)!
  const ride = z.path.filter((p, i) => i > 0 && rides(line, z.path[i - 1]!, p))
  expect(ride.length).toBeGreaterThan(20)                                           // along the curve, not one chord across it
  expect(z.out != null && round(z.out, 1)).toBe(79)                                 // where calendar + 21 reaches 100 %
})
