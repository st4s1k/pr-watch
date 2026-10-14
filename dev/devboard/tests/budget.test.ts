// The gate's budget mode on the board (budget.ts; the maintainer, 2026-10-14: "will builds still happen the whole week alongside
// with my own use?", then "A" of mockups/usage-builds-budget, 40 %): the builds' own line and use, when they go
// on, where the week runs out (you and PR Watch at this week's pace, the builds along their line); the card's rows as
// the mockup's; the chart's blue lines with no pause, resume, catch-up or zig-zag; the Bar view's words; the box that
// sets the budget and the dropdown that picks the mode; the queue's pause lines and the Day view's room by the line.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { allowedAt, budgetGoOn, budgetPlan, weekPath } from '../hooks/budget.ts'
import { CHART_ROWS } from '../hooks/chart.ts'
import { roomOf } from '../hooks/dayroom.ts'
import { cuts } from '../hooks/forecast.ts'
import { gateJson, gateOf, gateParts } from '../hooks/gate.ts'
import { widthOf } from '../hooks/gatebox.tsx'
import { inFlow, type Node } from '../hooks/layout.ts'
import type { BoardData, QueueItem, Usage } from '../hooks/model.ts'
import { PALETTES, type Rgb } from '../hooks/palette.ts'
import { dayHm } from '../hooks/reader/clock.ts'
import { weekTone } from '../hooks/usagebar.ts'
import { weekPixels } from '../hooks/weekchart.ts'
import { marksOf } from '../hooks/weekmarks.ts'
import { BUDGET, BUDGET_WEEK, BUGS_IDLE, SHIPPING } from './fixtures.ts'
import { board, face, find, findAll, GATE, must, opened, pick, runs, said, stubs } from './kit.tsx'

const B60 = BUDGET.usage!                                                        // the mockup's: a budget of 60 %
const B40: Usage = { ...B60, gate_budget: 40 }                                   // the one agreed
const near = (n: number | null | undefined) => (n == null ? n : Math.round(n * 100) / 100)
const BOX = ' '.repeat(widthOf(100))
const modeFace = (b: Node) => face(findAll(must(b, 'tb-u-gate-mode'), 'Button')[0]!)
const lines = (u: Usage, cols: number, pictures = true) =>
  inFlow(must(board({ ...SHIPPING, usage: u }, cols, { pictures }), 'usage')).map((n) => (n.type === 'Image' ? '[chart]' : said(n)))

test('the plan: the builds wait flat till their line reaches them, then ride it; the others at this week\'s pace', () => {
  const p = budgetPlan(BUDGET_WEEK, B60)!
  expect([near(p.back![0]), p.back![1], p.waits, near(p.others)]).toEqual([60.33, 36.2, true, 13.93])   // 36.2 of 60 %: 60.3 % in
  expect(near(p.out)).toBe(63.48)                                                // 95 % at their go-on, then 1.6 % a day more
  expect(marksOf(BUDGET_WEEK, B60).map((m) => [m.kind, m.time])).toEqual([['out', 'Fri 18:40'], ['back', 'Fri 13:20']])   // no catch-up
  const p40 = budgetPlan(BUDGET_WEEK, B40)!
  expect([near(p40.back![0]), near(p40.out)]).toEqual([90.5, 65.42])             // the week runs out first: you and PR Watch alone
  expect(marksOf(BUDGET_WEEK, B40).map((m) => m.time)).toEqual(['Fri 21:50', 'Sun 16:00'])
  const under = budgetPlan({ ...BUDGET_WEEK, builds: [[0, 0], [10, 2], [21, 4], [31.58, 6]] }, B40)!   // their line at 12.6 %
  expect([under.waits, under.back]).toEqual([false, null])                      // they climb to it at their usual pace, then on it
  expect(near(under.path.at(-1)![0])).toBe(near(under.out))
  expect(budgetPlan(BUDGET_WEEK, { ...B60, gate_budget: undefined })).toBeNull()  // the pause line's mode
  expect(weekPath(BUDGET_WEEK, B60)).toMatchObject({ waits: false, back: null, meets: null })   // the week itself never waits
  expect(budgetPlan(BUDGET_WEEK, { ...B60, gate_budget: 0 })!.back).toBeNull()   // no budget: they never go on
})

test('the gate in budget mode: no pause mark; the builds wait over their line, the week red; its words', () => {
  expect(gateOf({ ...B60, gate_held: false })).toEqual({ on: true, pause: null, pauses: false, waits: true })   // 36.2 over 19.2
  expect(gateOf({ ...B60, gate_held: false, gate_builds: 10, series: undefined }).waits).toBe(false)
  expect(gateOf({ ...B60, gate_free: true }).waits).toBe(false)
  expect([weekTone(B60), weekTone({ ...B60, gate_held: false, gate_builds: 10, series: undefined })]).toEqual(['error', 'warning'])
  expect(gateParts(B60, 'builds go on about Fri 13:20')).toEqual(['builds 36 % of their 60 %', 'builds go on about Fri 13:20', 'no pause from Sun 19:59'])
  expect(gateJson({ points: 35, on: true, gap: 5, resume: true, budget: 40 })).toBe('{"points":35,"budget":40}')
})

test("the card as mockup A: the builds' row and box, when they go on, you and PR Watch, the run-out, the calendar", () => {
  const shown = lines(B60, 100)
  const at = shown.indexOf('[chart]')
  expect(shown.slice(at - 2, at).map((t) => t.trim())).toEqual(['Fri 18:40', 'Fri 13:20'])
  expect(shown.slice(at + 2)).toEqual(['',
    '┇ builds 36 % of their 60 % · by now they may use 19 % ·  ' + BOX,
    'builds go on about Fri 13:20, in about 48 h', '',
    '  you 23 % · PR Watch 8 % · together 14 % a day · never held', '',
    "┇ runs out about Fri 18:40 · at this week's pace", '',
    '┃ calendar 32 % · resets Mon 07:59', '',
    'no pause from Sun 19:59'])
  const b = board(BUDGET, 100, { pictures: true })
  expect(modeFace(b)).toBe("gate: Builds' budget ▾")
  expect(find(must(b, 'w-usage'), 'gate-box')?.props?.props).toEqual({ points: 60, on: true, max: 100 })
  expect(runs(must(b, 'u-gate')).filter(([, c]) => c === 'permission')).toEqual([['┇ ', 'permission'], ['19 %', 'permission']])   // blue
  expect(runs(must(b, 'u-out')).filter(([, c]) => c === 'error').map(([t]) => t)).toEqual(['┇ ', 'runs out', 'Fri 18:40'])
  expect(find(b, 'u-resume')).toBeUndefined()                                    // no resume line in this mode
  const narrow = lines(B40, 60)                                                  // the words give; the dropdown its own row
  expect(narrow.slice(narrow.indexOf('┃ calendar 32 % · resets Mon 07:59') - 9, -4).slice(0, 3))
    .toEqual(['', '┇ builds 36 % of their 40 % ·  ' + BOX.slice(1), '  '])
})

test('the chart: the builds blue, their line blue and dashed, the wait amber, no pause or resume line', () => {
  const P = PALETTES.dark
  const count = (src: { rgba: string }, c: Rgb, full = false) => {
    const bytes = Uint8Array.from(atob(src.rgba), (ch) => ch.charCodeAt(0))
    let n = 0
    for (let i = 0; i < bytes.length; i += 4) if (bytes[i] === c.r && bytes[i + 1] === c.g && bytes[i + 2] === c.b && bytes[i + 3]! > 0 && (!full || bytes[i + 3] === 255)) n += 1
    return n
  }
  const src = weekPixels(BUDGET_WEEK, B60, P, 96, CHART_ROWS)
  expect([count(src, P.blue) > 200, count(src, P.warning, true), count(src, P.warning) > 20, count(src, P.success) > 20]).toEqual([true, 0, true, true])
  const pause = weekPixels(BUDGET_WEEK, { ...B60, gate_budget: undefined }, P, 96, CHART_ROWS)
  expect([count(pause, P.blue), count(pause, P.warning, true) > 50]).toEqual([0, true])   // the pause line's mode: no blue, the amber line
})

test("the Bar view: the builds' share and the run-out; while they wait, when they go on", () => {
  const bar = board(BUDGET, 100, { pictures: true, chart: 'bar' })
  expect(said(must(bar, 'u-bar-words'))).toBe('builds 36 % of their 60 % · runs out Fri 18:40')
  expect(said(must(bar, 'u-bar-wait'))).toBe('builds wait · go on about Fri 13:20, in about 48 h')
  expect(said(must(board(BUDGET, 100), 'u-bar-wait'))).toBe('builds wait · go on about Fri 13:20, in about 48 h')   // no pictures
  const calm = { ...BUDGET, usage: { ...B60, gate_held: false, series: { ...BUDGET_WEEK, builds: [[0, 0], [31.58, 6]] as [number, number][] } } }
  expect([find(board(calm, 100), 'u-bar-wait'), said(must(board(calm, 100), 'u-bar-words'))]).toEqual([undefined, 'builds 6 % of their 60 % · runs out Thu 15:10'])
})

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
  expect(cuts(lists, { ...u, gate_on: false }).queue).toEqual([])                 // the gate off: none
  expect(cuts(lists, { ...u, gate_budget: undefined, gate_points: 50 }).queue).toEqual([])   // the pause line's mode: far off
})

test("the Day view's room by the builds' line: the next build fits under it, or waits till it climbs; its words", () => {
  const q = (title: string, cost: number, building = false): QueueItem => ({ n: 1, title, size: 'S', kind: 'bug', building, cost })
  const world = (u: Partial<Usage>): BoardData => ({ ...SHIPPING, usage: { ...B40, week: 30, calendar: 10, gate_held: false, gate_builds: 2,
    series: undefined, pace_line: LINE, week_unit: 10, ...u }, queue: { ...SHIPPING.queue!, next: [q('a', 10, true), q('b', 5)], count: 2 },
    bugs: { ...BUGS_IDLE, queue: { ...BUGS_IDLE.queue!, next: [q('x', 5)], count: 1 } } })
  const room = roomOf(world({}))!                                                // 2 + 1 running + 0.5: under 4 %
  expect([room.fits, room.budget, room.at]).toEqual([true, true, null])
  const waits = roomOf(world({ gate_builds: 3 }))!                               // 4.5 % over 4 %: their line there 18.9 h in
  expect([waits.fits, dayHm(new Date(waits.at!))]).toEqual([false, 'Tue 02:54'])
  expect(roomOf(world({ gate_on: false }))).toBeNull()
  expect(roomOf(world({ week: 99 }))!.fits).toBe(false)                          // the week would pass 100 %
  const day = board(BUDGET, 100, { pictures: true, chart: 'day' })               // the Day view keeps working: the week's forecast
  expect([find(day, 'day-chart')?.type, said(must(day, 'u-day-pace'))]).toEqual(['Image', "At this week's usual pace, the week does not run out before 08:00."])
})

test('the box sets the budget up to 100, the dropdown picks the mode; gate.json follows, the other numbers kept', async ($, on) => {
  const { calls, clock } = stubs(on, [BUDGET])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'gate-box' }))?.type).toBe('Client')
  await ui.key({ key: 'up', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":35,"budget":61}'])
  for (const k of ['1', '0', '0', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":35,"budget":100}'])
  await pick(ui, 'u-gate-mode', 'pause')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":35}'])          // the pause line: the budget dropped
  await pick(ui, 'u-gate-mode', 'budget')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":35,"budget":40}'])   // back to the budget: 40 %
})
