// The week chart's marks (weekmarks.ts): where the week runs out at the gate and where the calendar catches up, their
// times above the chart, the later one a row up when they would touch; the days from midnight; the card's lines for
// them, a blank line before each, "no pause from" last.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CHART_ROWS, scale, sizeOf } from '../hooks/chart.ts'
import { dayRow } from '../hooks/components/WeekChart.tsx'
import { inFlow } from '../hooks/layout.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { mix, PALETTES, type Rgb } from '../hooks/palette.ts'
import { weekPixels } from '../hooks/weekchart.ts'
import { catchesUp, columnOf, daysOf, goesOn, marksOf, midnights, runsOut, timeRows, type Mark } from '../hooks/weekmarks.ts'
import { SHIPPING } from './fixtures.ts'
import { board, find, must, runs, said } from './kit.tsx'

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
// The maintainer's board on 2026-10-14 01:28: 61.9 % used of a week from Mon 07:59, the gate at 40 points
const TODAY: WeekSeries = { points: [[0, 0], [5, 10], [15, 40], [24.69, 61.9]], from: 0, opens: 92.86, days: DAYS, start: '2026-10-12T07:59' }
const U: Usage = { ...SHIPPING.usage!, week: 61, calendar: 25, pace: '38 % ahead', gate_points: 40, gate_opens: 'Sun 19:59',
  week_resets: 'Mon 19 07:59', series: TODAY }
// A % to six places, so 61.9 % compares whole (the kit has no toBeCloseTo)
const near = (n: number | null | undefined) => (n == null ? n : Math.round(n * 1e6) / 1e6)

test('runs out where the pause line reaches 100 %, the calendar catches up at the week used now; each with its time', () => {
  const out = runsOut(TODAY, U)!                                                    // the zig-zag's end (zigzag.ts)
  expect([out > 60, out < 60 + 5, near(catchesUp(TODAY))]).toEqual([true, true, 61.9])   // after the pause line's, within a wait
  expect(marksOf(TODAY, U).map((m) => [m.kind, m.time])).toEqual([['out', 'Fri 15:20'], ['meet', 'Fri 16:00']])
  expect(runsOut(TODAY, { ...U, gate_on: false })!).toBeLessThan(60)                 // the gate off: straight on, sooner
  expect(runsOut(TODAY, { ...U, gate_points: 5 })!).toBeGreaterThan(TODAY.opens)     // held till the week's last 12 h
  expect(runsOut({ ...TODAY, points: [[70, 90]] }, U)).toBeNull()                    // already behind now
  expect(catchesUp({ ...TODAY, points: [[50, 40]] })).toBeNull()                     // behind the calendar
  expect(near(catchesUp({ ...TODAY, from: 50, points: [[60, 30]] }))).toBe(65)    // after a refill: the pace line from 50
  expect(marksOf({ ...TODAY, start: undefined }, U)).toEqual([])                     // no start said: no times, no marks
})

test("the days start at midnight, this Mac's: Wed 01:28 is past the Wed line", () => {
  const mid = midnights(TODAY)!
  expect(mid.length).toBe(7)
  expect(near(mid[0])).toBe(near(((16 + 1 / 60) / 168) * 100))                      // Tue 00:00
  expect(mid[1]).toBeLessThan(TODAY.points.at(-1)![0])                               // Wed 00:00, before now
  const days = daysOf(TODAY)!
  expect(days.names).toEqual(['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun', 'Mon'])
  expect(dayRow(days.names, 96, days.at)).toMatch(/^Mon {6}Tue /)                    // Mon's 16 h are 9 columns
  expect(midnights({ start: '2026-10-12T00:00' })!.map((x) => Math.round(x * 100) / 100)).toEqual([14.29, 28.57, 42.86, 57.14, 71.43, 85.71])
  expect([midnights({}), daysOf({})]).toEqual([null, null])
})

test('the times on top of their lines: the later one a row up when they would touch, one row when apart', () => {
  const close = timeRows(marksOf(TODAY, U), 96, CHART_ROWS)
  expect(close.map((r) => r.map((p) => p.mark.time))).toEqual([['Fri 16:00'], ['Fri 15:20']])
  for (const p of close.flat()) expect(p.start + Math.floor(p.mark.time.length / 2)).toBe(columnOf(p.mark.x, 96, CHART_ROWS))
  const apart: Mark[] = [{ kind: 'out', x: 75, time: 'Sat 14:00' }, { kind: 'meet', x: 45, time: 'Thu 11:40' }]
  expect(timeRows(apart, 96, CHART_ROWS).map((r) => r.map((p) => p.mark.time))).toEqual([['Thu 11:40', 'Sat 14:00']])
  expect(timeRows([{ kind: 'meet', x: 100, time: 'Mon 07:50' }], 40, CHART_ROWS)[0]![0]!.end).toBe(39)   // kept within the chart
})

// How many pixels of a picture are `c`, at any strength (`thin`: only the softened ones, as the dashed drops draw)
function count(src: { rgba: string }, c: Rgb, thin = false) {
  const bytes = Uint8Array.from(atob(src.rgba), (ch) => ch.charCodeAt(0))
  let n = 0
  for (let i = 0; i < bytes.length; i += 4) if (bytes[i] === c.r && bytes[i + 1] === c.g && bytes[i + 2] === c.b && bytes[i + 3]! > 0 && (!thin || bytes[i + 3]! < 255)) n += 1
  return n
}

test('the chart draws the red upright where the week runs out and the dotted lines to the calendar; neither when not there', () => {
  const P = PALETTES.dark
  const src = weekPixels(TODAY, U, P, 96, CHART_ROWS)
  const grey = mix(P.track, P.tick, 0.45)                                            // the calendar's
  expect([count(src, P.error) > 50, count(src, P.tick, true) > 50]).toEqual([true, true])   // the catch-up thin, in white
  const calm = weekPixels({ ...TODAY, points: [[24.69, 20]] }, { ...U, gate_on: false }, P, 96, CHART_ROWS)
  expect([count(calm, P.error), count(calm, P.tick, true), count(calm, grey, true)]).toEqual([0, 0, 0])
  expect(count(src, P.success)).toBeGreaterThan(50)                                 // the resume line, 5 under the pause line
  expect(count(weekPixels(TODAY, { ...U, gate_gap: 0 }, P, 96, CHART_ROWS), P.success)).toBe(0)   // none without a gap
  expect(count(weekPixels(TODAY, { ...U, gate_resume: false }, P, 96, CHART_ROWS), P.success)).toBe(0)   // nor switched off
})

test('the card: the times above the chart, a line for each mark with a blank line before it, "no pause from" last', () => {
  const b = board({ ...SHIPPING, usage: U }, 100, { pictures: true })               // one column: the card 100 wide
  const shown = inFlow(must(b, 'usage')).map((n) => (n.type === 'Image' ? '[chart]' : said(n)))
  const at = shown.indexOf('[chart]')
  expect(shown.slice(at - 2, at).map((t) => t.trim())).toEqual(['Fri 16:00', 'Fri 15:20'])
  expect(shown.slice(-6)).toEqual(['', "┇ runs out · at this week's usual pace, 1.3 % an hour: builds run about 7 h, then wait about 8 h", '',
    '┋ calendar catches up · if you use nothing more',
    '', 'no pause from Sun 19:59'])
  expect(runs(must(b, 'u-out'))[0]).toEqual(['┇ ', 'error'])
  const plain = inFlow(must(board({ ...SHIPPING, usage: U }, 100), 'usage')).map(said)   // no chart: no marks' lines
  expect(plain.slice(-5)).toEqual([expect.stringMatching(/^┇ pause 65 %/), '', expect.stringMatching(/^┇ resume 60 % · gap /), '',
    'no pause from Sun 19:59'])
})

test('builds wait now: a thin green line from the dot to the resume line, a green ring and upright there, its time in green', () => {
  const W = { ...U, gate_points: 30 }                                                // the pause line at 54.7 %: 61.9 % waits
  const g = goesOn(TODAY, W)!                                                        // where the resume line reaches 61.9 %
  expect([near(g.x), g.y, g.time, near(g.hours)]).toEqual([36.9, 61.9, 'Wed 22:00', near((36.9 - 24.69) * 1.68)])
  expect(marksOf(TODAY, W).map((m) => [m.kind, m.time])).toEqual([['out', 'Sat 11:50'], ['meet', 'Fri 16:00'], ['back', 'Wed 22:00']])
  expect(goesOn(TODAY, U)).toBeNull()                                                // under the pause line: no wait
  const P = PALETTES.dark
  const { width, height } = sizeOf(96, CHART_ROWS)
  const at = scale(width, height, [0, 100], [0, 100])
  const [now, back, meet] = [at([24.69, 61.9]), at([36.9, 61.9]), at([61.9, 61.9])]
  const row = (src: { rgba: string }, c: Rgb, from: number, to: number) => {         // softened pixels of `c` on the dot's row
    const bytes = Uint8Array.from(atob(src.rgba), (ch) => ch.charCodeAt(0))
    let n = 0
    for (let x = Math.round(from) + 8; x < Math.round(to) - 8; x++) {
      const i = (Math.round(now[1]) * width + x) * 4
      if (bytes[i] === c.r && bytes[i + 1] === c.g && bytes[i + 2] === c.b && bytes[i + 3]! < 255) n += 1
    }
    return n
  }
  const waits = weekPixels(TODAY, W, P, 96, CHART_ROWS)
  expect([row(waits, P.success, now[0], back[0]) > 20, row(waits, P.tick, now[0], back[0])]).toEqual([true, 0])   // green, then
  expect(row(waits, P.tick, back[0], meet[0])).toBeGreaterThan(20)                  // the catch-up's white from the ring on
  expect(count(waits, P.success, true)).toBeGreaterThan(count(weekPixels(TODAY, U, P, 96, CHART_ROWS), P.success, true) + 50)   // its upright
  const b = board({ ...SHIPPING, usage: W }, 100, { pictures: true })
  expect(runs(must(b, 'u-times-0')).filter(([, c]) => c === 'success')).toEqual([['Wed 22:00', 'success']])
  expect(runs(must(b, 'u-back'))).toEqual([['builds go on about ', 'inactive'], ['Wed 22:00', 'success'], [', in about 21 h', 'inactive']])
  expect(find(b, 'u-gap-back')).toBeUndefined()                                     // no mark line of its own: u-back says it
})

test('Bar: in Ghostty the pick draws the one-row bar, its ticks and the boxes in their places, no picture', () => {
  const bar = board({ ...SHIPPING, usage: U }, 100, { pictures: true, chart: 'bar' })
  const rows = inFlow(must(bar, 'usage')).map((n) => n.props?.key)
  expect([must(bar, 'week').type, rows.includes('week-chart')]).toEqual(['Raster', false])
  expect(rows.slice(rows.indexOf('week'), rows.indexOf('week') + 2)).toEqual(['week', 'u-gap-week'])
})
