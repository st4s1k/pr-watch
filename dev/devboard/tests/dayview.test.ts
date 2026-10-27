// The Usage card's Day view (specs/usage-day-accepted.png): "Week ▾" picks the week or the day in Ghostty only; the
// day's window across the reset's hour, its height to 10 %, the zig-zag at this week's usual pace and where it first
// meets the pause line (100 % with the gate off), the hours every 3 h with that time in place of the hour it covers, the line's wordings, its
// pixels (no zig-zag over the pause line), and the pick kept across a reload.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CHART_ROWS, clip, scale, sizeOf } from '../hooks/chart.ts'
import { hoursRow, paceSays } from '../hooks/components/DayChart.tsx'
import { dayPixels } from '../hooks/daychart.ts'
import { chartOf, dayOf, dayWindow, HOUR, type Day } from '../hooks/dayview.ts'
import { climbRate } from '../hooks/zigzag.ts'
import type { BoardData, Usage, WeekSeries } from '../hooks/model.ts'
import { PALETTES } from '../hooks/palette.ts'
import type { Seg } from '../hooks/text.ts'
import { FLAT, SHIPPING } from './fixtures.ts'
import { board, face, findAll, fits, opened, pick, said, stubs } from './kit.tsx'

const P = PALETTES.dark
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
const text = (segs: Seg[]) => segs.map((s) => ('t' in s ? s.t : '')).join('')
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

test('past the pause line\'s end the pace meets 100 %: a pause point over 100 %, the week\'s last 12 h', () => {
  const at = (pts: [number, number][], u: Partial<Usage> = {}) => dayFor({ ...WEEK, ...u, series: { ...WEEK.series!, points: pts.map(([h, y]) => [x(h), y]) } })
  const saturday = at([[0, 0], [124, 84], [126, 88], [128, 92]])                    // Sat 15:59, 2 % an hour; the line ended at 13:59
  expect([saturday.pause, hm(sure(saturday.at)), saturday.low, saturday.line!.at(-1)![0]]).toEqual([false, '20:00', 0, 75])
  expect(near(saturday.high, 100 - saturday.base)).toBe(true)                         // the pace meets 100 % within the day
  const sunday = at([[0, 0], [150, 90], [154, 94], [157, 97]], { gate_points: 5 })  // Sun 20:59: past 19:59, no pause
  expect([sunday.pause, hm(sure(sunday.at)), sunday.line!.at(-1)![0]]).toEqual([false, '00:00', x(156)])
  expect(text(paceSays(sunday, 80, 'warning'))).toBe("At this week's usual pace, the week runs out at about 00:00.")
  expect(text(paceSays(at([[0, 0], [154, 97], [157, 100]], { gate_on: false }), 80, 'warning'))).toBe('The week has run out.')
})

test('after a refill the day\'s lines start at it: the used, the calendar and the pause line at 0 %', () => {
  const s = { ...WEEK.series!, from: 50, points: [[50, 0], [x(87), 3], [x(90), 6]] as [number, number][] }   // Thu 19:59
  const d = sure(dayOf(s, { ...WEEK, series: s }))
  expect([d.used[0], d.calendar[0], d.line![0], d.low]).toEqual([[50, 0], [50, 0], [50, 0], 0])
  expect([d.cross, d.pause, text(paceSays(d, 80, 'warning'))]).toEqual([null, true, "At this week's usual pace, builds do not pause before 08:00."])
})

test('a line that leaves the chart is cut where it leaves, its slope kept', () => {
  expect(clip([[0, 20], [10, 60]], [40, 100])).toEqual([[5, 40], [10, 60]])          // the calendar from under the foot
  expect(clip([[0, 50], [10, 150]], [40, 100])).toEqual([[0, 50], [5, 100]])         // the pace over the top
  expect([clip([[0, 0], [10, 10]], [40, 100]), clip([[0, 50], [9, 50]], [40, 100])]).toEqual([null, [[0, 50], [9, 50]]])
})

test("the line under the chart: when builds pause, when the week runs out, that nothing happens before the day's end", () => {
  const says = (u: Usage, room = 80) => text(paceSays(dayFor(u), room, 'warning'))
  expect(says(WEEK)).toBe("At this week's usual pace, 3.0 % an hour: builds pause about 21:40.")
  expect(says({ ...WEEK, gate_on: false, series: series([0, 0, 0, 40, 50, 60, 70]) })).toBe("At this week's usual pace, the week runs out at about 17:00.")
  expect(says({ ...WEEK, series: series([0, 0, 0, 9.7, 9.8, 9.9, 10]) })).toBe("At this week's usual pace, builds do not pause before 08:00.")
  expect(says({ ...WEEK, gate_on: false })).toBe("At this week's usual pace, the week does not run out before 08:00.")
  expect(says({ ...WEEK, series: series([0, 0, 0, 10, 20, 25, 30]) })).toBe('Builds wait now, till about 16:20 (in about 2 h).')   // the line at 30 %
  expect(says({ ...WEEK, gate_resume: true, gate_held: true, series: series([0, 0, 0, 10, 20, 24, 27]) }))         // under 28.6 %, over 23.6 %
    .toBe('Builds wait now, till about 19:40 (in about 6 h).')
  expect([says(WEEK, 45), says(WEEK, 30)]).toEqual(['At this pace: builds pause about 21:40.', 'Builds pause about 21:40.'])
  expect(paceSays(dayFor(WEEK), 80, 'warning')[1]).toEqual({ t: '21:40', c: 'warning', b: true })   // the time in the week's tone
})

test('the hours every 3 h where each starts; the time the pace meets the line in place of the hour it covers', () => {
  const d = dayFor(WEEK)
  const row = hoursRow({ ...d, cross: null }, 48, 'warning')
  expect(text(row)).toBe('08    11    14    17    20    23    02    05    ')
  expect(text(hoursRow(d, 48, 'warning'))).toBe('08    11    14    17     21:40      02    05    ')   // centred: covers 20, 23
  expect(text(hoursRow(d, 96, 'warning')).slice(44, 64)).toBe('    20   21:40  23  ')                      // room for both
  expect(hoursRow(d, 48, 'warning')).toContainEqual({ t: '21:40', c: 'warning', b: true })
  for (const width of [33, 43, 56, 136]) expect(text(hoursRow(d, width, 'warning')).length).toBe(width)
})

test("the day's pixels: the ring where the pace meets the line, nothing there without it", () => {
  const d = dayFor(WEEK)
  const lit = (day: Day) => {
    const bytes = Uint8Array.from(atob(dayPixels(day, P.warning, P, 40, CHART_ROWS).rgba), (c) => c.charCodeAt(0))
    let n = 0
    for (let i = 3; i < bytes.length; i += 4) if (bytes[i]) n += 1
    return n
  }
  expect(lit(d)).toBeGreaterThan(lit({ ...d, cross: null, zig: [] }))
  expect([dayPixels(d, P.warning, P, 40, CHART_ROWS).width, dayPixels(d, P.warning, P, 40, CHART_ROWS).height]).toEqual([640, 192])
})

test('with the resume line on: the wait, the go-on in green in the hour row, a green ring there, and the words with both', () => {
  const on = { ...WEEK, gate_resume: true }                                          // the gap 5: a wait of 8.4 h
  const d = dayFor(on)
  expect([hm(sure(d.turn?.pause)), d.turn?.wait != null && Math.round(d.turn.wait), hm(sure(d.turn?.on))]).toEqual(['21:40', 8, '06:10'])                  // 8.4 h after 21:44, to 10 min
  expect(text(paceSays(d, 120, 'warning'))).toBe("At this week's usual pace, 3.0 % an hour: builds pause about 21:40, wait about 8 h, go on about 06:10.")
  expect([text(paceSays(d, 80, 'warning')), text(paceSays(d, 45, 'warning'))])
    .toEqual(['At this pace: builds pause about 21:40, wait about 8 h, go on about 06:10.', 'Builds pause about 21:40, go on about 06:10.'])
  expect(paceSays(d, 120, 'warning').at(-2)).toEqual({ t: '06:10', c: 'success', b: true })
  expect(hoursRow(d, 96, 'warning')).toContainEqual({ t: '06:10', c: 'success', b: true })
  const green = (day: Day) => {
    const bytes = Uint8Array.from(atob(dayPixels(day, P.warning, P, 40, CHART_ROWS).rgba), (c) => c.charCodeAt(0))
    let n = 0
    for (let i = 0; i < bytes.length; i += 4) if (bytes[i] === P.success.r && bytes[i + 1] === P.success.g && bytes[i + 2] === P.success.b) n += 1
    return n
  }
  expect(green(d)).toBeGreaterThan(green({ ...d, back: null }))                       // the ring and its drop
  const late = dayFor({ ...on, series: series([0, 0, 0, 1, 4, 7, 8]) })              // slower: the go-on past the day's end
  expect(text(paceSays(late, 120, 'warning'))).toMatch(/: builds pause about \d\d:\d\d, wait about 8 h, go on about Tue \d\d:\d\d\.$/)
})

test('while builds wait now: the flat part thin and green to where they go on, its ring and time, the words with how long', () => {
  const held = dayFor({ ...WEEK, gate_resume: true, gate_held: true, series: series([0, 0, 0, 10, 20, 24, 27]) })   // flat at 27 %
  expect([held.over, hm(sure(held.turn?.on)), held.back![1]]).toEqual([true, '19:40', 27])   // the resume line at 27 %: 19:44
  expect([45, 30, 20].map((room) => text(paceSays(held, room, 'warning'))))
    .toEqual(['Builds wait now, till about 19:40.', 'Builds wait till 19:40.', 'Builds wait now.'])
  expect(paceSays(held, 80, 'warning')[1]).toEqual({ t: '19:40', c: 'success', b: true })   // green, as its ring
  expect(hoursRow(held, 96, 'warning')).toContainEqual({ t: '19:40', c: 'success', b: true })
  const far = dayFor({ ...WEEK, gate_resume: true, gate_held: true, gate_gap: 20, series: series([0, 0, 0, 10, 20, 24, 27]) })
  expect([far.back, text(paceSays(far, 80, 'warning'))]).toEqual([null, 'Builds wait now, till about Tue 21:00 (in about 31 h).'])
  const { width, height } = sizeOf(40, CHART_ROWS)                                  // the dot's row, from it to the ring
  const at = scale(width, height, [held.from, held.to], [held.low, held.high])
  const [now, back] = [at(held.used.at(-1)!), at(held.back!)]
  const thin = (day: Day) => {
    const bytes = Uint8Array.from(atob(dayPixels(day, P.error, P, 40, CHART_ROWS).rgba), (c) => c.charCodeAt(0))
    let n = 0
    for (let x = Math.round(now[0]) + 8; x < Math.round(back[0]) - 8; x++) {
      const i = (Math.round(now[1]) * width + x) * 4
      if (bytes[i] === P.warning.r && bytes[i + 1] === P.warning.g && bytes[i + 2] === P.warning.b && bytes[i + 3]! < 255) n += 1   // amber
    }
    return n
  }
  expect([thin(held) > 20, thin({ ...held, over: false })]).toEqual([true, 0])       // dashed: about half of the row
})

test("no zig-zag over the pause line where it rides it, as the week's: the climb to it, the ring and the flat wait stay", () => {
  const { width, height } = sizeOf(40, CHART_ROWS)
  const red = (day: Day, left: number, right: number) => {                         // the zig-zag in red, 8 pixels in from each column
    const bytes = Uint8Array.from(atob(dayPixels(day, P.error, P, 40, CHART_ROWS).rgba), (c) => c.charCodeAt(0))
    let n = 0
    for (let y = 0; y < height; y++) {
      for (let x = Math.round(left) + 8; x < Math.round(right) - 8; x++) {
        const i = (y * width + x) * 4
        if (bytes[i] === P.error.r && bytes[i + 1] === P.error.g && bytes[i + 2] === P.error.b && bytes[i + 3]! > 0) n += 1
      }
    }
    return n
  }
  const d = dayFor(WEEK)                                                             // the resume line off: up to the line, then on it
  const at = scale(width, height, [d.from, d.to], [d.low, d.high])
  const [now, cross, end] = [at(d.used.at(-1)!)[0], at(sure(d.cross))[0], at([d.to, 0])[0]]
  expect([red(d, now, cross) > 20, red(d, cross, end)]).toEqual([true, 0])         // the climb; nothing over the amber line
  expect(red({ ...d, cross: null }, cross - 12, cross + 12)).toBeLessThan(red(d, cross - 12, cross + 12))   // its ring stays
  expect(red(dayFor({ ...WEEK, gate_gap: 0, gate_resume: true }), cross, end)).toBe(0)   // no gap: the same
  expect(red(dayFor({ ...WEEK, gate_resume: true }), cross, end)).toBeGreaterThan(20)   // a gap: it waits flat, as before
  const held = dayFor({ ...WEEK, series: series([0, 0, 0, 10, 20, 25, 30]) })       // builds wait: flat to the line, then on it
  expect(red(held, at(sure(held.back))[0], end)).toBe(0)
})

const DATA: BoardData = { ...SHIPPING, usage: WEEK }

test('"Week ▾" in Ghostty: Day draws the day, its hours and its line, fitting from 60 to 140 columns; elsewhere no dropdown', () => {
  for (let cols = 60; cols <= 140; cols += 5) {
    const b = board(DATA, cols, { pictures: true, chart: 'day' })
    fits(b, cols)
    expect([face(sure(findAll(b, 'Button').find((n) => n.props?.key === 'u-chart'))), findAll(b, 'Image')[0]?.props?.key]).toEqual(['Day ▾', 'day-chart'])
    expect(said(sure(findAll(b, 'Box').find((n) => n.props?.key === 'u-day-pace')))).toMatch(/21:40\.$/)
  }
  const week = board(DATA, 140, { pictures: true })
  expect([face(sure(findAll(week, 'Button').find((n) => n.props?.key === 'u-chart'))), findAll(week, 'Image')[0]?.props?.key]).toEqual(['Week ▾', 'week-chart'])
  const before = board({ ...DATA, usage: { ...WEEK, series: { ...WEEK.series!, start: undefined } } }, 140, { pictures: true, chart: 'day' })
  expect(findAll(before, 'Image')[0]?.props?.key).toBe('week-chart')               // no start said yet: the week
  const plain = board(DATA, 140, { chart: 'day' })
  expect([findAll(plain, 'Image'), findAll(plain, 'Button').some((n) => n.props?.key === 'u-chart')]).toEqual([[], false])
})

test('a pick of the chart is kept in $.state at once', async ($, on) => {
  const kept: unknown[] = []
  on('state.set', ($, e, next) => {
    if (e.key === 'chart') kept.push(e.value)
    return next(e)
  })
  stubs(on, [DATA], { term: 'ghostty' })
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'week-chart' })).toBeDefined()
  await pick(ui, 'u-chart', 'day')
  expect(kept).toEqual(['day'])
  expect([await ui.find({ key: 'week-chart' }), (await ui.find({ key: 'day-chart' }))?.type]).toEqual([undefined, 'Image'])
})

test('a board started afresh (a reload) draws the chart kept in $.state; a kept word that is no choice gives the week', async ($, on) => {
  on('state.get', ($, e, next) => (e.key === 'chart' ? { value: { value: 'day', version: 1 } } : next(e)) as never)
  stubs(on, [DATA], { term: 'ghostty' })
  const ui = await opened($, 140)
  expect([(await ui.find({ key: 'day-chart' }))?.type, await ui.find({ key: 'week-chart' })]).toEqual(['Image', undefined])
  expect([chartOf('day'), chartOf('week'), chartOf('month'), chartOf(undefined)]).toEqual(['day', 'week', 'week', 'week'])
})
