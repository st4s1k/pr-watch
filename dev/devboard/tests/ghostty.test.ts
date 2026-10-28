// The board in Ghostty (specs/board-ghostty.md): which terminal it draws in, block bars there (moving ones too) and
// today's bars elsewhere, the half-cell end, the week as a chart with the days under it (its pixels at a few points,
// where the pause line ends, drawn again only when a number changed), one row and no picture outside Ghostty, in the
// desktop app or with no hours read, the hours read only when asked: with the pane open, in any terminal.
import { expect, type Engine } from 'claude-code/testing'
import type { On } from 'claude-code'
import { test } from './test.ts'
import { type At, CELL, CHART_ROWS, heightAt, scale, sizeOf } from '../hooks/chart.ts'
import { GATE_MS } from '../hooks/gate.ts'
import { dayRow } from '../hooks/components/WeekChart.tsx'
import { journeyShape } from '../hooks/journey.ts'
import { height } from '../hooks/layout.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { drawCells } from '../hooks/paint.ts'
import { mix, PALETTES } from '../hooks/palette.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { usage } from '../hooks/reader/usage.ts'
import { drawsBlocks, drawsPictures } from '../hooks/terminal.ts'
import { pauseLine, weekPicture, weekPixels } from '../hooks/weekchart.ts'
import { FLAT, JOURNEY, SHIPPING } from './fixtures.ts'
import { board, colours, findAll, fits, must, opened, pane, rgb, start, stubs, TOOLS } from './kit.tsx'
import { fakeIo, STATE } from './world.ts'

const P = PALETTES.dark
const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
const SERIES: WeekSeries = { points: [[10, 2], [20, 10], [30, 25], [40, 44]], from: 0, opens: 92.86, days: DAYS }
// Ahead, the card drawn at every width; the same week behind, in green
const AHEAD: Usage = { ...SHIPPING.usage!, ...FLAT, week: 44, calendar: 28, pace: '16 % ahead', gate_points: 25, series: SERIES }
const BEHIND: Usage = { ...AHEAD, calendar: 50, pace: '6 % to spare' }
const chars = (cells: { 0: string }[]) => cells.map((c) => c[0]).join('')

test('the terminal: Ghostty draws block bars and pictures, the others not; with no TERM_PROGRAM, block bars alone', () => {
  expect([drawsBlocks('ghostty'), drawsPictures('ghostty')]).toEqual([true, true])
  for (const term of ['Apple_Terminal', 'vscode', 'tmux', '', undefined]) expect([drawsBlocks(term), drawsPictures(term)]).toEqual([false, false])
  const dir = '/Applications/Ghostty.app/Contents/Resources/ghostty'
  expect([drawsBlocks(undefined, dir), drawsPictures(undefined)]).toEqual([true, false])   // a session Claude Code's daemon runs
  expect(drawsBlocks('tmux', dir)).toBe(false)                              // tmux in Ghostty: tmux says so
})

test('a session with no TERM_PROGRAM, Ghostty\'s own variable set: block bars, the week as one row, not a chart', async ($, on) => {
  // the maintainer, 2026-10-14: Claude Code moved the session into a process its daemon started, with
  // GHOSTTY_RESOURCES_DIR in its environment and no TERM_PROGRAM; there Claude Code shows a picture's words, not it
  stubs(on, [{ ...SHIPPING, usage: AHEAD }], { ghostty: true })
  const ui = await opened($, 140)
  expect(colours(String((await ui.find({ key: 'journey' }))?.props.cells)).map((c) => c[0]).join('')).toMatch(/^▄+ /)
  expect(await ui.find({ key: 'week-chart' })).toBeUndefined()
  expect(await ui.find({ key: 'week' })).toBeDefined()
})

test('block bars in Ghostty: half blocks, the fill ending at half a cell, marks in their colours; elsewhere today\'s', () => {
  const week = { kind: 'usage', usage: { ...AHEAD, calendar: 28 }, thin: true } as const
  expect(chars(drawCells(week, 35, P, 0))).toBe('─'.repeat(10) + '┃' + '─'.repeat(4) + '╴' + '─┇─┇' + '─'.repeat(15))   // resume, pause
  const blocks = drawCells(week, 35, P, 0, true)                                    // the card's: each mark a whole cell, no gap
  expect(chars(blocks)).toBe('▄'.repeat(10) + '█' + '▄'.repeat(4) + '▖' + '▄█▄█' + '▄'.repeat(15))   // resume, pause
  expect([blocks[10]![1], blocks[17]![1], blocks[19]![1], blocks[15]![1]]).toEqual([P.tick, P.success, P.warning, P.warning])   // the calendar, resume, gate, fill's end
  expect(chars(drawCells({ ...week, thin: false }, 35, P, 0, true))).toBe('▄'.repeat(10) + '▏' + '▄'.repeat(4) + '▖' + '▄▏▄▏' + '▄'.repeat(15))   // the calm line's: thin
  const mini = { kind: 'mini', fraction: 0.5 } as const
  expect(drawCells(mini, 3, P, 0, true)).toEqual([['▄', P.blue], ['▖', P.blue], ['▄', P.track]])
  expect(drawCells(mini, 3, P, 0)).toEqual([['─', P.blue], ['─', P.track], ['─', P.track]])
  const journey = { kind: 'journey', shape: journeyShape(JOURNEY, 40), live: true } as const
  expect(chars(drawCells(journey, 40, P, 3, true))).toMatch(/^▄+ ▄+ ▄+ ▄+$/)              // no thin line for now
  expect(chars(drawCells(journey, 40, P, 3))).toMatch(/^━+ ━+ ━+ ━+$/)
})

test('in a Ghostty session the bars are blocks and the week a chart; in another terminal the board stays as it is', async ($, on) => {
  stubs(on, [{ ...SHIPPING, usage: AHEAD }], { term: 'ghostty' })
  const ui = await opened($, 140)
  expect(colours(String((await ui.find({ key: 'journey' }))?.props.cells)).map((c) => c[0]).join('')).toMatch(/^▄+ /)
  const chart = await ui.find({ key: 'week-chart' })
  expect([chart?.type, chart?.props.rows, chart?.props.columns]).toEqual(['Image', CHART_ROWS, (await ui.find({ key: 'u-days' }))?.text.length])
  expect(await ui.find({ key: 'week' })).toBeUndefined()
})

test('in Ghostty the moving bars repaint in blocks too', async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING], { term: 'ghostty' })
  await opened($, 140)
  await clock.advance(1000)
  expect(colours(calls.painted.journey || '').map((c) => c[0]).join('')).toMatch(/^▄[▄ ]*$/)
})

test('Ghostty with the board in the desktop app: no picture there, the week in text', async ($, on) => {
  stubs(on, [{ ...SHIPPING, usage: AHEAD }], { term: 'ghostty' })
  const ui = await opened($, 140, 'desktop')
  expect(await ui.find({ key: 'week-chart' })).toBeUndefined()
  expect((await ui.find({ key: 'week' }))?.type).toBe('Box')
})

const LINE = 'last 5 h 1 M\n44 % of this 5 h window (resets 14:20) · 44 % of the week (resets Mon 12 08:00) · calendar 28 %, 16 % ahead\n'
const usagePy = (series: string) => (argv: string[]) => (argv.includes('--series') ? series : argv[0] === TOOLS + '/run-queue.sh' && argv[1] === 'usage' ? LINE : '')

// How often a session's own read asked run-queue.sh usage for the hours: with the pane closed (the status line's read), then
// open
async function seriesRuns($: Engine, on: On, term: string) {
  const { calls, clock } = stubs(on, [], { term, world: { files: {}, runs: usagePy('{}') } })
  const asked = () => calls.runs.filter((a) => a[0] === TOOLS + '/run-queue.sh' && a[1] === 'usage' && a.includes('--series')).length
  await start($)
  await clock.advance(1000)
  const closed = asked()
  await $.command.run({ command: 'devboard', args: '' } as never)
  await $.ui.mount({ ...pane(140), surface: 'terminal' } as never)
  await clock.advance(1000)
  return [closed, asked()]
}

test("the hours are asked only with the pane open", async ($, on) => {
  expect(await seriesRuns($, on, 'ghostty')).toEqual([0, 1])
})

test("Terminal.app's board asks for the hours too, with the pane open: the words under its bar", async ($, on) => {
  expect(await seriesRuns($, on, 'Apple_Terminal')).toEqual([0, 1])
})

test('in Terminal.app: today\'s bars, the week one row, no picture', async ($, on) => {
  stubs(on, [{ ...SHIPPING, usage: AHEAD }], { term: 'Apple_Terminal' })
  const ui = await opened($, 140)
  expect(colours(String((await ui.find({ key: 'journey' }))?.props.cells)).map((c) => c[0]).join('')).toMatch(/^━+ /)
  expect([(await ui.find({ key: 'week' }))?.type, (await ui.find({ key: 'week' }))?.props.rows]).toEqual(['Raster', 1])
  expect(await ui.find({ key: 'week-chart' })).toBeUndefined()
})

test('the chart: 6 rows by the card\'s width, the days under it, fitting from 60 to 140 columns; no picture without hours', () => {
  for (let cols = 60; cols <= 140; cols += 5) {
    const b = board({ ...SHIPPING, usage: AHEAD }, cols, { pictures: true })
    fits(b, cols)
    const [image] = findAll(b, 'Image')
    expect(image?.props?.rows).toBe(CHART_ROWS)
    // the chart and its days, where elsewhere the bar, a blank row and its words
    expect(height(must(b, 'usage')) - height(must(board({ ...SHIPPING, usage: AHEAD }, cols), 'usage'))).toBe(CHART_ROWS + 1 - 3)
  }
  const plain = board({ ...SHIPPING, usage: AHEAD }, 140)
  expect(findAll(plain, 'Image')).toEqual([])
  expect(must(plain, 'week').props?.rows).toBe(1)
  const none = board({ ...SHIPPING, usage: { ...AHEAD, series: undefined } }, 140, { pictures: true })
  expect([findAll(none, 'Image'), must(none, 'week').type]).toEqual([[], 'Raster'])
})

test("the days' names where each day starts; their first letters where a day is narrow", () => {
  expect(dayRow(DAYS, 35)).toBe('Mon  Tue  Wed  Thu  Fri  Sat  Sun  ')
  expect(dayRow(DAYS, 21)).toBe('M  T  W  T  F  S  S  ')
  expect(dayRow(DAYS, 50).length).toBe(50)
})

// A picture's bytes, and one pixel of it: [r, g, b, alpha]
const bytesOf = (src: { rgba: string }) => Uint8Array.from(atob(src.rgba), (c) => c.charCodeAt(0))
const pixel = (src: { rgba: string; width: number }, x: number, y: number) => {
  const bytes = bytesOf(src)
  const i = (y * src.width + x) * 4
  return [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]
}
const solid = (c: { r: number; g: number; b: number }) => [c.r, c.g, c.b, 255]

test("the chart's pixels: the calendar's ends, the dot at now, clear elsewhere; the pause line only with the gate on", () => {
  const src = weekPixels(SERIES, BEHIND, P, 40, CHART_ROWS)
  expect([src.width, src.height]).toEqual([40 * CELL.x, CHART_ROWS * CELL.y])
  const grey = solid(mix(P.track, P.tick, 0.45))
  const [x30, y30] = scale(src.width, src.height, [0, 100], [0, 100])([30, 30]).map(Math.round) as [number, number]
  expect([pixel(src, x30, y30), pixel(src, 633, 6)]).toEqual([grey, grey])              // the calendar at 30 %, its end (Monday 100 %)
  expect([pixel(src, 257, 106), pixel(src, 261, 106)]).toEqual([solid(P.success), solid(P.success)])   // now: 40 %, 44 %
  expect(pixel(src, 600, 150)[3]).toBe(0)
  const amber = (s: { rgba: string }) => {
    const bytes = bytesOf(s)
    let n = 0
    for (let i = 0; i < bytes.length; i += 4) if (rgb({ r: bytes[i]!, g: bytes[i + 1]!, b: bytes[i + 2]! }) === rgb(P.warning)) n += 1
    return n
  }
  expect(amber(src)).toBeGreaterThan(100)
  expect(amber(weekPixels(SERIES, { ...BEHIND, gate_on: false }, P, 40, CHART_ROWS))).toBe(0)
})

test('a wide pane keeps the cell shape: past the widest picture it is smaller in both ways, so Ghostty has nothing to crop', () => {
  // the maintainer, 2026-10-28: the week chart's top looked cut off (the calendar reached the top at Sun 15:00, the 100 %
  // step missing): the width stopped at 2048 and the height did not, so a picture of 200 columns was too flat for its box
  for (const columns of [40, 128, 150, 200, 255]) {
    const { width, height } = sizeOf(columns, CHART_ROWS)
    expect([columns, Math.abs(width / height / ((columns * CELL.x) / (CHART_ROWS * CELL.y)) - 1) < 0.01, width <= 2048]).toEqual([columns, true, true])
  }
  const src = weekPixels(SERIES, BEHIND, P, 200, CHART_ROWS)                          // the calendar's end is still in the picture's corner
  expect([src.width, src.height]).toEqual(Object.values(sizeOf(200, CHART_ROWS)))
  expect(pixel(src, src.width - 7, 6)).toEqual(solid(mix(P.track, P.tick, 0.45)))
})

test('the pause line: a curve from where the pace line starts, up to the week\'s last 12 h or 100 %; none with the gate off', () => {
  const ends = (line: At[] | null) => line && [line[0], line.at(-1)]
  const flat = pauseLine(SERIES, BEHIND)!                                            // a sharp corner, 100 times the calendar's pace
  expect(ends(flat)).toEqual([[0, 0], [75, 100]])                                    // from 0, 100 % on Saturday
  expect([heightAt(flat, 10), heightAt(flat, 50)]).toEqual([35, 75])                 // the calendar plus 25 from the first bit on
  const curve = pauseLine(SERIES, { ...BEHIND, gate_pause_start: undefined, gate_corner: undefined })!   // the defaults: 2, corner 1
  expect([Math.round(heightAt(curve, 5) * 100) / 100, Math.round(heightAt(curve, 30) * 100) / 100]).toEqual([10, 54.99])   // twice the calendar, then calendar + 25 less the corner
  expect(ends(pauseLine(SERIES, { ...BEHIND, gate_points: 5 }))).toEqual([[0, 0], [92.86, 97.86]])   // the last 12 h first
  expect(ends(pauseLine({ ...SERIES, from: 50 }, BEHIND))).toEqual([[50, 0], [87.5, 100]])           // after a refill: from 0 there too
  expect([pauseLine(SERIES, { ...BEHIND, gate_on: false }), pauseLine(SERIES, { ...BEHIND, gate_points: 100 })]).toEqual([null, null])
})

test('the picture is drawn again only when a number in it changed', () => {
  const first = weekPicture(SERIES, AHEAD, P, 40, CHART_ROWS)
  expect(weekPicture({ ...SERIES, days: [...DAYS] }, { ...AHEAD }, P, 40, CHART_ROWS)).toBe(first)
  const moved = weekPicture({ ...SERIES, points: [...SERIES.points, [41, 45]] }, AHEAD, P, 40, CHART_ROWS)
  expect(moved).not.toBe(first)
  expect(weekPicture(SERIES, { ...AHEAD, gate_points: 10 }, P, 40, CHART_ROWS)).not.toBe(moved)
  const before = weekPicture(SERIES, AHEAD, P, 40, CHART_ROWS)
  expect(weekPicture(SERIES, { ...AHEAD, gate_points: 3 }, P, 40, CHART_ROWS, true)).toBe(before)   // the gate's box pressed: kept
  expect(weekPicture(SERIES, { ...AHEAD, gate_points: 3 }, P, 40, CHART_ROWS)).not.toBe(before)     // then drawn as written
})

test('the chart follows the gate GATE_MS after the last press, while gate.json is still being written', async ($, on) => {
  // the maintainer, 2026-10-15: "it takes a couple of seconds to update the chart when changing budget value"
  const { calls, clock } = stubs(on, [{ ...SHIPPING, usage: AHEAD }], { term: 'ghostty', slowMv: 5000 })
  const ui = await opened($, 140)
  const picture = async () => JSON.stringify((await ui.find({ key: 'week-chart' }))?.props.source)
  const before = await picture()                                                    // compared as booleans: a picture is ~0.7 MB
  for (let i = 0; i < 3; i++) await ui.key({ key: 'up', in: 'gate-box' })
  expect((await picture()) === before).toBe(true)                                   // pressed: the picture stays
  await clock.advance(GATE_MS + 200)                                                 // the timer, then the next frame
  expect(calls.runs.filter((a) => a[0] === '/bin/mv').length).toBe(1)               // the write runs, its rename slow
  const after = await picture()
  expect(after === before).toBe(false)                                              // the chart follows already
  await clock.advance(5000)                                                          // the write lands: the same picture
  expect((await picture()) === after).toBe(true)
})

test('the hours are read only when asked, kept a minute, and nothing from a series usage did not give', async () => {
  const plain = fakeIo({ runs: usagePy(JSON.stringify(SERIES)) })
  expect((await usage(plain, filesOf(plain)))?.series).toBeUndefined()
  expect(plain.ran.some((a) => a.includes('--series'))).toBe(false)
  const asked = fakeIo({ runs: usagePy(JSON.stringify(SERIES) + '\n') })
  expect((await usage(asked, filesOf(asked), true))?.series).toEqual(SERIES)
  expect(asked.files[STATE + '/.progress-series']).toBe(JSON.stringify(SERIES))
  for (const said of ['{}', 'not json', JSON.stringify({ ...SERIES, days: ['Mon'] })]) {
    const io = fakeIo({ runs: usagePy(said) })
    expect((await usage(io, filesOf(io), true))?.series).toBeUndefined()
  }
})
