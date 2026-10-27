// The gate's room on the Usage card's Day chart (hooks/dayroom.ts, the mockup gate-room.png): at now, on the dot, what
// the builds running still spend, then the next build's cost on top; green under the pause line, red over it with a
// dotted line to a ring where builds go on, that time in the hour row and the words under the chart; at true size on
// the chart's scale; no bar with the gate off or no next build.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CHART_ROWS, scale, sizeOf } from '../hooks/chart.ts'
import { hoursRow, roomSays } from '../hooks/components/DayChart.tsx'
import { barOf, dayPixels } from '../hooks/daychart.ts'
import { nextBuild, roomOf, type Room } from '../hooks/dayroom.ts'
import { dayOf, HOUR, type Day } from '../hooks/dayview.ts'
import type { BoardData, QueueItem, Usage, WeekSeries } from '../hooks/model.ts'
import { PALETTES, type Rgb } from '../hooks/palette.ts'
import type { Seg } from '../hooks/text.ts'
import { BUGS_IDLE, FLAT, SHIPPING } from './fixtures.ts'
import { board, findAll, fits, said } from './kit.tsx'

const P = PALETTES.dark
const START = new Date(2026, 9, 12, 7, 59)                        // the week resets Monday 07:59
const H = 3600 * 1000
const x = (hours: number) => hours * HOUR
const iso = (hours: number) => new Date(START.getTime() + hours * H).toISOString()
const text = (segs: Seg[]) => segs.map((s) => ('t' in s ? s.t : '')).join('')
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

// How many pixels of the picture are `c`
function count(day: Day, c: Rgb) {
  const bytes = Uint8Array.from(atob(dayPixels(day, P.warning, P, 40, CHART_ROWS).rgba), (ch) => ch.charCodeAt(0))
  let n = 0
  for (let i = 0; i < bytes.length; i += 4) if (bytes[i] === c.r && bytes[i + 1] === c.g && bytes[i + 2] === c.b && bytes[i + 3] === 255) n += 1
  return n
}

test("the room's figures: the builds running, the next build's cost, in % of the week, as the runners' gate counts them", () => {
  const r = roomFor(world())
  expect([near(r.running, 2), near(r.cost, 7), r.fits, r.at]).toEqual([true, true, true, null])   // 10 + 2 + 7 under 28.6
  const stopped = world()
  const off = { ...stopped, bugs: { ...stopped.bugs!, runner: { ...stopped.bugs!.runner, running: false } } }
  expect(near(roomFor(off).cost, 5)).toBe(true)                    // the bug runner off: the runner's next, b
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

test('it fits: the green top under the pause line, no ring, "next build fits"', () => {
  const day = dayFor(roomFor(world()))
  expect([day.ring, text(roomSays(day)), roomSays(day)[0]]).toEqual([null, 'next build fits · about 7.0 % · under the pause line',
    { t: 'next build fits', c: 'success' }])
  const timed = { ...day, room: { ...day.room!, minutes: 70 } }                    // its expected time, then less as room shrinks
  expect([text(roomSays(timed)), text(roomSays(timed, 55)), text(roomSays(timed, 30))])
    .toEqual(['next build fits · about 7.0 % · 1 h 10 min · under the pause line', 'next build fits · about 7.0 % · under the pause line', 'next build fits'])
  expect(roomSays(timed).at(-2)).toEqual({ t: 'pause', c: 'warning' })             // "pause" in amber
  expect([count(day, P.success) > 0, count(day, P.error)]).toEqual([true, 0])
  expect(text(hoursRow({ ...day, cross: null }, 48, 'warning'))).toBe('08    11    14    17    20    23    02    05    ')
})

test('it waits: the red top, the ring at the gate\'s go-on time, that time in the hour row and the words', () => {
  const r = roomFor(world(200))                                    // 10 + 2 + 20: 32 % over 28.6
  expect([r.fits, hm(sure(r.at))]).toEqual([false, '19:44'])       // the pause line climbs to 32 % at 19:44:36, as usage.py says
  const day = dayFor(r)
  const ring = sure(day.ring)
  expect([near(ring[0], ((sure(r.at) - START.getTime()) / H) * HOUR), near(ring[1], 32)]).toEqual([true, true])
  expect([count(day, P.error) > 0, count(day, P.success)]).toEqual([true, 0])
  expect(count(day, P.warning)).toBeGreaterThan(count({ ...day, ring: null }, P.warning))   // the ring and its drop
  const row = hoursRow({ ...day, cross: null }, 48, 'warning')
  expect(text(row)).toBe('08    11    14    17 19:44    23    02    05    ')   // in place of 20
  expect(row).toContainEqual({ t: '19:44', c: 'warning', b: true })
  expect(roomSays(day)).toEqual([{ t: 'next build waits till ', c: 'error' }, { t: '19:44', c: 'warning', b: true },
    { t: ' · about 20.0 % · over the ', c: 'inactive' }, { t: 'pause', c: 'warning' }, { t: ' line', c: 'inactive' }])
  const later = dayFor({ ...r, at: START.getTime() + 30 * H })     // past the day: its day, no ring
  expect([later.ring, text(roomSays(later))]).toEqual([null, 'next build waits till Tue 13:59 · about 20.0 % · over the pause line'])
  expect(text(roomSays(dayFor({ ...r, at: null, opens: 'Sun 20:00' })))).toBe('next build waits till Sun 20:00 · about 20.0 % · over the pause line')
})

test("the room's time and the pace's both in the hour row when apart; the room's when they would touch", () => {
  const day = dayFor(roomFor(world(200)))                          // the pace meets the pause line at 21:40
  expect(text(hoursRow(day, 96, 'success')).slice(36, 64)).toBe('17       19:44   21:40  23  ')   // 20 under them
  expect(text(hoursRow(day, 48, 'success'))).toBe('08    11    14    17 19:44    23    02    05    ')
  for (const width of [33, 43, 56, 136]) expect(text(hoursRow(day, width, 'success')).length).toBe(width)
})

test("the bar's heights are the figures' on the chart's scale, and the chart is tall enough for its top", () => {
  const day = dayFor({ running: 2, cost: 25, fits: false, at: null, opens: '', minutes: null })
  expect(Math.abs(day.high - 39.3) < 0.05).toBe(true)                            // 10 + 27 = 37: under the zig-zag's end, on the pause line at 39.3
  const { width, height } = sizeOf(40, CHART_ROWS)
  const at = scale(width, height, [day.from, day.to], [day.low, day.high])
  const bar = barOf(day, at)
  const px = (pct: number) => (pct / (day.high - day.low)) * (height - 1 - 12)   // the chart's height less its edges
  expect([near(bar.base - bar.running, px(2)), near(bar.running - bar.top, px(25))]).toEqual([true, true])
  const tall = dayFor({ running: 2, cost: 50, fits: false, at: null, opens: '', minutes: null })
  expect(near(tall.high, 62)).toBe(true)                             // 10 + 52: the chart grows to the room's top
})

test('a small build is a few pixels, never a minimum, yet always shows: 0.2 % of the week', () => {
  for (const used of [10, 9.97, 9.9, 9.83]) {                      // the dot anywhere within a pixel
    const s = { ...SERIES, points: SERIES.points.map(([h, y], k) => [h, k === 6 ? used : y] as [number, number]) }
    const day = sure(dayOf(s, WEEK, { running: 0, cost: 0.2, fits: true, at: null, opens: '', minutes: null }))
    expect(count(day, P.success)).toBeGreaterThan(0)
    expect(count(day, P.success)).toBeLessThan(17 * 3)             // 17 pixels wide, under 3 high
  }
})

test('the board: the Day view says the room under its pace line, fitting from 60 to 140 columns; none in the Week view', () => {
  for (let cols = 60; cols <= 140; cols += 5) {
    const b = board(world(200), cols, { pictures: true, chart: 'day' })
    fits(b, cols)
    expect(said(sure(findAll(b, 'Box').find((n) => n.props?.key === 'u-day-room')))).toMatch(/^next build waits till 19:44/)
  }
  const week = board(world(200), 140, { pictures: true })
  expect(findAll(week, 'Box').some((n) => n.props?.key === 'u-day-room')).toBe(false)
  const off = board(world(200, { gate_on: false }), 140, { pictures: true, chart: 'day' })
  expect(findAll(off, 'Box').some((n) => n.props?.key === 'u-day-room')).toBe(false)
})
