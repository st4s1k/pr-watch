// The week chart's marks (weekmarks.ts): where the week runs out at the gate and where the calendar catches up, their
// times above the chart, the later one a row up when they would touch; no catch-up after the run-out, anywhere; the
// days from midnight; the card's lines for
// them, a blank line before each, "no pause from" last; while builds wait, where they go on; no zig-zag over the pause
// line; the Bar view's words under its bar, while builds wait its row saying when they go on, and the gate's boxes on
// their lines whatever the card draws above them.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CHART_ROWS, scale, sizeOf } from '../hooks/chart.ts'
import { dayRow } from '../hooks/components/WeekChart.tsx'
import { frame, height, inFlow, type Node } from '../hooks/layout.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { mix, PALETTES, type Rgb } from '../hooks/palette.ts'
import { pauseLine, weekPixels } from '../hooks/weekchart.ts'
import { catchesUp, columnOf, daysOf, goesOn, marksOf, midnights, runsOut, timeRows, type Mark } from '../hooks/weekmarks.ts'
import { zigzag } from '../hooks/zigzag.ts'
import { BUDGET, SHIPPING } from './fixtures.ts'
import { board, find, must, runs, said, shownAll } from './kit.tsx'

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
// The maintainer's board on 2026-10-14 01:28: 61.9 % used of a week from Mon 07:59, the gate at 40 points
const TODAY: WeekSeries = { points: [[0, 0], [5, 10], [15, 40], [24.69, 61.9]], from: 0, opens: 92.86, days: DAYS, start: '2026-10-12T07:59' }
const U: Usage = { ...SHIPPING.usage!, week: 61, calendar: 25, pace: '38 % ahead', gate_points: 40, gate_opens: 'Sun 19:59',
  week_resets: 'Mon 19 07:59', series: TODAY }
// The gate 2 points lower: the week runs out later (Fri 23:50), so the calendar catches up first (Fri 16:00). With U
// it would catch up after the run-out (Fri 15:20), and is not shown
const FIRST: Usage = { ...U, gate_points: 38 }
// A % to six places, so 61.9 % compares whole (the kit has no toBeCloseTo)
const near = (n: number | null | undefined) => (n == null ? n : Math.round(n * 1e6) / 1e6)

test('runs out where the pause line reaches 100 %, the calendar catches up at the week used now; each with its time', () => {
  const out = runsOut(TODAY, U)!                                                    // the zig-zag's end (zigzag.ts)
  expect([out > 60, out < 60 + 5, near(catchesUp(TODAY))]).toEqual([true, true, 61.9])   // after the pause line's, within a wait
  expect(marksOf(TODAY, FIRST).map((m) => [m.kind, m.time])).toEqual([['out', 'Fri 23:50'], ['meet', 'Fri 16:00']])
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
  const close = timeRows(marksOf(TODAY, FIRST), 96, CHART_ROWS)
  expect(close.map((r) => r.map((p) => p.mark.time))).toEqual([['Fri 23:50'], ['Fri 16:00']])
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
  const src = weekPixels(TODAY, FIRST, P, 96, CHART_ROWS)
  const grey = mix(P.track, P.tick, 0.45)                                          // the calendar's
  expect([count(src, P.error) > 50, count(src, P.tick, true) > 50]).toEqual([true, true])   // the catch-up thin, in white
  const calm = weekPixels({ ...TODAY, points: [[24.69, 20]] }, { ...U, gate_on: false }, P, 96, CHART_ROWS)
  expect([count(calm, P.error), count(calm, P.tick, true), count(calm, grey, true)]).toEqual([0, 0, 0])
  expect(count(src, P.success)).toBeGreaterThan(50)                                 // the resume line, 5 under the pause line
  expect(count(weekPixels(TODAY, { ...U, gate_gap: 0 }, P, 96, CHART_ROWS), P.success)).toBe(0)   // none without a gap
  expect(count(weekPixels(TODAY, { ...U, gate_resume: false }, P, 96, CHART_ROWS), P.success)).toBe(0)   // nor switched off
})

test('the card: the times above the chart, a line for each mark with a blank line before it, "no pause from" last', () => {
  const b = board({ ...SHIPPING, usage: FIRST }, 100, { pictures: true })           // one column: the card 100 wide
  const shown = inFlow(must(b, 'usage')).map((n) => (n.type === 'Image' ? '[chart]' : said(n)))
  const at = shown.indexOf('[chart]')
  expect(shown.slice(at - 2, at).map((t) => t.trim())).toEqual(['Fri 23:50', 'Fri 16:00'])
  expect(shown.slice(-6)).toEqual(['', "┇ runs out · at this week's usual pace, 1.3 % an hour: builds run about 7 h, then wait about 8 h", '',
    '┋ calendar catches up · if you use nothing more',
    '', 'no pause from Sun 19:59'])
  expect(runs(must(b, 'u-out'))[0]).toEqual(['┇ ', 'error'])
  const plain = inFlow(must(board({ ...SHIPPING, usage: U }, 100), 'usage')).map(said)   // no chart: no marks' lines
  expect(plain.slice(-5)).toEqual([expect.stringMatching(/^┇ +pause 65 %$/), '', expect.stringMatching(/^┇ +resume gap +resume 60 %$/), '',
    'no pause from Sun 19:59'])
})

test('a catch-up after the run-out shows nowhere: no mark, white line, time, legend row or words; before it, all of them', () => {
  expect(near(catchesUp(TODAY))! > runsOut(TODAY, U)!).toBe(true)                    // Fri 16:00, after Fri 15:20
  expect(marksOf(TODAY, U).map((m) => [m.kind, m.time])).toEqual([['out', 'Fri 15:20']])
  expect(marksOf(TODAY, FIRST).map((m) => m.kind)).toEqual(['out', 'meet'])           // before it: shown
  expect(marksOf({ ...TODAY, points: [[70, 90]] }, U).map((m) => m.kind)).toEqual(['meet'])   // no run-out: shown
  const P = PALETTES.dark
  expect([count(weekPixels(TODAY, U, P, 96, CHART_ROWS), P.tick, true), count(weekPixels(TODAY, FIRST, P, 96, CHART_ROWS), P.tick, true) > 50])
    .toEqual([0, true])                                                               // the white dotted line and upright
  const after = board({ ...SHIPPING, usage: U }, 100, { pictures: true })
  expect([said(must(after, 'u-times-0')).trim(), find(after, 'u-times-1'), find(after, 'u-meet'), find(after, 'u-gap-meet')])
    .toEqual(['Fri 15:20', undefined, undefined, undefined])                          // one time above the chart, no legend row
  const before = board({ ...SHIPPING, usage: FIRST }, 100, { pictures: true })
  expect([find(before, 'u-times-1'), said(must(before, 'u-meet'))]).toEqual([expect.anything(), '┋ calendar catches up · if you use nothing more'])
  const words = (u: Usage) => said(must(board({ ...SHIPPING, usage: u }, 100, { pictures: true, chart: 'bar' }), 'u-bar-words'))
  expect([words(U), words(FIRST)]).toEqual(['runs out Fri 15:20 · builds run about 7 h, wait about 8 h',
    'runs out Fri 23:50 · catches up Fri 16:00 · builds run about 7 h, wait about 8 h'])
})

test('builds wait now: a thin green line from the dot to the resume line, a green ring and upright there, its time in green', () => {
  const W = { ...U, gate_points: 30 }                                                // the pause line at 54.7 %: 61.9 % waits
  const g = goesOn(TODAY, W)!                                                        // where the resume line reaches 61.9 %
  expect([near(g.x), g.y, g.time, g.when, near(g.hours)]).toEqual([36.9, 61.9, 'Wed 22:00', '22:00', near((36.9 - 24.69) * 1.68)])
  expect(goesOn(TODAY, { ...W, gate_points: 20 })!.when).toBe('Thu 14:50')                 // not today's: with its day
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
  expect([row(waits, P.warning, now[0], back[0]) > 20, row(waits, P.success, now[0], back[0]) < 6, row(waits, P.tick, now[0], back[0])])
    .toEqual([true, true, 0])                                                      // the wait in amber, only the ring green
  expect(row(waits, P.tick, back[0], meet[0])).toBeGreaterThan(20)                  // the catch-up's white from the ring on
  expect(count(waits, P.success, true)).toBeGreaterThan(count(weekPixels(TODAY, U, P, 96, CHART_ROWS), P.success, true) + 50)   // its upright
  const b = board({ ...SHIPPING, usage: W }, 100, { pictures: true })
  expect(runs(must(b, 'u-times-0')).filter(([, c]) => c === 'success')).toEqual([['Wed 22:00', 'success']])
  expect(runs(must(b, 'u-gate-words'))).toEqual([['pause 55 % · builds go on about ', 'inactive'], ['Wed 22:00', 'success'],
    [', in about 21 h', 'inactive']])
  expect(find(b, 'u-gap-back')).toBeUndefined()                                     // no mark line of its own: the gate's words say it
})

// How many pixels of a picture are `c`, at any strength, from the column `left` to `right` (8 pixels in from each),
// those `keep` keeps (by column and row)
function inside(src: { rgba: string; width: number; height: number }, c: Rgb, left: number, right: number, keep = (_x: number, _y: number) => true) {
  const bytes = Uint8Array.from(atob(src.rgba), (ch) => ch.charCodeAt(0))
  let n = 0
  for (let y = 0; y < src.height; y++) {
    for (let x = Math.round(left) + 8; x < Math.round(right) - 8; x++) {
      const i = (y * src.width + x) * 4
      if (bytes[i] === c.r && bytes[i + 1] === c.g && bytes[i + 2] === c.b && bytes[i + 3]! > 0 && keep(x, y)) n += 1
    }
  }
  return n
}

test('no zig-zag over the pause line where it rides it (no gap, the resume line off); its climbs, waits and run-out stay', () => {
  const P = PALETTES.dark
  const { width, height } = sizeOf(96, CHART_ROWS)
  const at = scale(width, height, [0, 100], [0, 100])
  const col = (x: number) => at([x, 0])[0]
  const W = { ...U, gate_points: 30 }                                                // builds wait: the week's tone red
  for (const off of [{ ...W, gate_resume: false }, { ...W, gate_gap: 0 }]) {
    const z = zigzag(TODAY, off)!                                                    // flat to the pause line, then on it to 100 %
    expect([near(z.back![0]), near(z.out), z.path.length]).toEqual([31.9, 70, 3])
    const src = weekPixels(TODAY, off, P, 96, CHART_ROWS)
    expect(inside(src, P.error, col(31.9), col(70))).toBe(0)                         // no red line over the amber one
    expect(inside(src, P.error, col(70) - 12, col(70) + 12)).toBeGreaterThan(50)    // the run-out upright
    expect(inside(src, P.warning, col(24.69), col(31.9))).toBeGreaterThan(20)       // the flat part, amber
  }
  expect(inside(weekPixels(TODAY, W, P, 96, CHART_ROWS), P.error, col(36.9), col(70))).toBeGreaterThan(50)   // a gap: up, flat, up, as before
  const A = { ...U, gate_points: 50, gate_resume: false }                           // under the pause line, amber: up to it, then on it
  const meets = zigzag(TODAY, A)!.meets!
  const [from, to] = pauseLine(TODAY, A)!
  const [[x0, y0], [x1, y1]] = [at(from), at(to)]
  const under = (x: number, y: number) => y > y0 + ((x - x0) * (y1 - y0)) / (x1 - x0) + 4   // below the pause line, off it
  expect(inside(weekPixels(TODAY, A, P, 96, CHART_ROWS), P.warning, col(24.69), col(meets), under)).toBeGreaterThan(20)   // the climb
})

// The row a card's line starts at as the terminal draws the card: its border, then every row before it, a bare string
// a row too (layout.ts counts elements only: such a string put the gate's boxes a row too high, 2026-10-14)
function rowOf(card: Node, key: string) {
  let row = frame(card).y
  for (const c of card.children || []) {
    if (typeof c !== 'string' && c.props?.key === key) return row
    row += typeof c === 'string' ? 1 : c.props?.position === 'absolute' ? 0 : height(c)
  }
  return -1
}

// Each box over the Usage card on its own line, and no bare string in the card; in budget mode the gate's alone
const BOXES = [['tg-gate-box', 'u-gate'], ['tg-resume-box', 'u-resume']] as const
function boxesOnTheirLines(b: Node, boxes: readonly (readonly [string, string])[] = BOXES) {
  const card = must(b, 'usage')
  expect((card.children || []).filter((c) => typeof c === 'string')).toEqual([])
  for (const [box, line] of boxes) {
    expect([box, must(b, box).props?.top]).toEqual([box, rowOf(card, line)])
  }
}

test("Bar: the one-row bar, the chart's news in words under it, the times in their marks' colours, the rest giving by width", () => {
  const words = 'runs out Fri 23:50 · catches up Fri 16:00 · builds run about 7 h, wait about 8 h'
  const bar = board({ ...SHIPPING, usage: FIRST }, 100, { pictures: true, chart: 'bar' })
  const rows = inFlow(must(bar, 'usage')).map((n) => n.props?.key)
  expect([must(bar, 'week').type, rows.includes('week-chart')]).toEqual(['Raster', false])
  expect(rows.slice(rows.indexOf('week'), rows.indexOf('week') + 4)).toEqual(['week', 'u-gap-bar', 'u-bar-words', 'u-gap-week'])   // a blank row first
  expect(said(must(bar, 'u-bar-words'))).toBe(words)
  expect(runs(must(bar, 'u-bar-words')).filter(([, c]) => c !== 'inactive')).toEqual([['Fri 23:50', 'error'], ['Fri 16:00', undefined]])
  expect(said(must(board({ ...SHIPPING, usage: FIRST }, 100), 'u-bar-words'))).toBe(words)      // no pictures: the same words
  expect(said(must(board({ ...SHIPPING, usage: FIRST }, 140, { pictures: true, chart: 'bar' }), 'u-bar-words')))
    .toBe('runs out Fri 23:50 · catches up Fri 16:00')                                    // a narrower card: the turn gives
  expect(find(board({ ...SHIPPING, usage: { ...U, series: undefined } }, 100), 'u-bar-words')).toBeUndefined()   // no hours read
})

test('Bar while builds wait: a row of its own over the words, when they go on and which tick they wait for', () => {
  const W = { ...U, gate_points: 30 }                                                // the pause line at 54.7 %: 61.9 % waits
  const bar = (u: Usage, cols = 100) => board({ ...SHIPPING, usage: u }, cols, { pictures: true, chart: 'bar' })
  const row = (u: Usage, cols?: number) => said(find(bar(u, cols), 'u-bar-wait'))
  const rows = inFlow(must(bar(W), 'usage')).map((n) => n.props?.key)
  expect(rows.slice(rows.indexOf('week'), rows.indexOf('week') + 4)).toEqual(['week', 'u-gap-bar', 'u-bar-wait', 'u-bar-words'])
  expect(row(W)).toBe('builds wait · go on about 22:00, in about 21 h, when the green tick passes 61 %')
  const shown = runs(must(bar(W), 'u-bar-wait'))
  expect(shown.slice(0, 3)).toEqual([['builds wait', 'error'], [' · go on about ', 'inactive'], ['22:00', 'success']])
  expect(shown.slice(3).every(([, c]) => c === 'inactive')).toBe(true)
  expect(shownAll(must(bar(W), 'u-bar-wait'), 'Text').filter((t) => t.props?.bold).map(said)).toEqual(['22:00'])
  expect(said(must(board({ ...SHIPPING, usage: W }, 100), 'u-bar-wait'))).toBe(row(W))    // no pictures: the same row
  expect(row({ ...W, gate_resume: false })).toBe('builds wait · go on about 13:30, in about 12 h, when the amber tick passes 61 %')
  expect(row({ ...W, gate_points: 20 })).toBe('builds wait · go on about Thu 14:50, in about 37 h, when the green tick passes 61 %')
  expect(row({ ...W, gate_gap: 30 })).toMatch(/, when the white tick passes 61 %$/)       // the resume line on the calendar
  expect([row(W, 80), row(W, 40)]).toEqual(['builds wait · go on about 22:00, in about 21 h', 'builds wait · go on about 22:00'])
  const unread = { ...W, series: undefined, gate_held: true, gate_back: 'Thu 14:20' }         // no hours read: usage.py's time
  expect([row(unread), row({ ...unread, gate_back: '' })])
    .toEqual(['builds wait · go on about Thu 14:20, when the green tick passes 61 %', 'builds wait · go on when the green tick passes 61 %'])
  for (const calm of [U, { ...W, gate_on: false }, { ...W, gate_free: true }, { ...unread, gate_held: false }]) {
    expect(find(bar(calm), 'u-bar-wait')).toBeUndefined()                         // not waiting, the gate off, the last 12 h
  }
})

test("the gate's boxes sit on their lines whatever the card draws above them: the bar and its words, the week, the day", () => {
  for (const chart of ['bar', 'week', 'day'] as const) boxesOnTheirLines(board({ ...SHIPPING, usage: U }, 100, { pictures: true, chart }))
  boxesOnTheirLines(board({ ...SHIPPING, usage: U }, 100))                                  // no pictures: the bar
  const W = { ...U, gate_points: 30 }                                                       // builds wait: the go-on in the gate's words
  boxesOnTheirLines(board({ ...SHIPPING, usage: W }, 100, { pictures: true }))
  boxesOnTheirLines(board({ ...SHIPPING, usage: W }, 100, { pictures: true, chart: 'bar' }))   // and the Bar's wait row
  boxesOnTheirLines(board({ ...SHIPPING, usage: W }, 100))                                  // no pictures: the row too
  expect(find(board({ ...SHIPPING, usage: W }, 100), 'u-bar-wait')).toBeDefined()
  for (const chart of ['bar', 'week', 'day'] as const) {                                    // budget mode: its three rows
    for (const cols of [60, 100]) boxesOnTheirLines(board(BUDGET, cols, { pictures: true, chart }), BOXES.slice(0, 1))
  }
  boxesOnTheirLines(board(BUDGET, 60), BOXES.slice(0, 1))
})

test("the gate's boxes sit on their lines with the words wrapped: beside the controls or under them, both modes, 3 lines", () => {
  const long = { ...U, gate_points: 30, series: undefined, gate_held: true, gate_back: 'Thu 14:20, after the long wait the week needs' }
  const wrapped = board({ ...SHIPPING, usage: long }, 74)                                   // the card 70 inside: the words in 33 columns
  expect(['u-gate-words', 'u-gate-words-1', 'u-gate-words-2'].map((k) => said(must(wrapped, k)).trim()))
    .toEqual(['pause 55 % · builds go on about', 'Thu 14:20, after the long wait', 'the week needs'])
  expect(find(wrapped, 'u-gate-words-3')).toBeUndefined()
  boxesOnTheirLines(wrapped)                                                                 // the resume box under the 3 lines
  for (const cols of [40, 60, 74, 100, 140]) {
    for (const usage of [long, U, { ...U, gate_points: 30 }, { ...U, gate_resume: false }]) boxesOnTheirLines(board({ ...SHIPPING, usage }, cols))
    boxesOnTheirLines(board(BUDGET, cols), BOXES.slice(0, 1))
    boxesOnTheirLines(board({ ...SHIPPING, usage: long }, cols, { pictures: true }))
  }
})

