// The gate's budget mode on the board (budget.ts; the maintainer, 2026-10-14: "will builds still happen the whole week alongside
// with my own use?", then "A" of mockups/usage-builds-budget, 40 %): the builds' own line and use, when they go
// on, where the week runs out (you and PR Watch at this week's pace, the builds along their line); the card's rows, the
// gate in three (the setting, the state, the time); the chart's blue lines with no pause, resume, catch-up or zig-zag;
// the Bar view's words, only what the gate's rows do not say; the box that sets the budget and the dropdown that picks
// the mode; the queue's pause lines and the Day view's room by the line; one go-on time in every view (the next build's).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { allowedAt, budgetGoOn, budgetPlan, reachesAt, weekPath } from '../hooks/budget.ts'
import { CHART_ROWS } from '../hooks/chart.ts'
import { roomOf, withNext } from '../hooks/dayroom.ts'
import { dayPixels } from '../hooks/daychart.ts'
import { dayOf } from '../hooks/dayview.ts'
import { cuts } from '../hooks/forecast.ts'
import { goOnSegs, stateSegs } from '../hooks/components/Budget.tsx'
import { allowedOf, gateJson, gateOf, gateParts, ownLine, todayOf } from '../hooks/gate.ts'
import { BARE } from '../hooks/gatebox.tsx'
import { inFlow, type Node } from '../hooks/layout.ts'
import type { BoardData, QueueItem, Usage, WeekSeries } from '../hooks/model.ts'
import { PALETTES, type Rgb } from '../hooks/palette.ts'
import { dayHm } from '../hooks/reader/clock.ts'
import { KEEP, segsWidth, wrapSegs, type Seg } from '../hooks/text.ts'
import { weekTone } from '../hooks/usagebar.ts'
import { weekPixels } from '../hooks/weekchart.ts'
import { marksOf } from '../hooks/weekmarks.ts'
import { BUDGET, BUDGET_WEEK, BUGS_IDLE, FLAT, SHIPPING } from './fixtures.ts'
import { board, face, find, findAll, GATE, must, opened, pick, runs, said, shownAll, stubs } from './kit.tsx'
import { count } from './pixelcount.ts'
import { cardRows, unwrapped } from './screen.ts'

const B60 = BUDGET.usage!                                                        // the mockup's: a budget of 60 %
const B40: Usage = { ...B60, gate_budget: 40 }                                   // the one agreed
const near = (n: number | null | undefined) => (n == null ? n : Math.round(n * 100) / 100)
const BOX = ' '.repeat(15 + BARE)                                                // the budget's box in a wide card: under the dropdown's column
const modeFace = (b: Node) => face(findAll(must(b, 'tb-u-gate-mode'), 'Button')[0]!)
const lines = (u: Usage, cols: number, pictures = true) => cardRows(board({ ...SHIPPING, usage: u }, cols, { pictures }), 'usage')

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

test("the Day view draws the builds' line and their own use in blue, its foot down to them; none in the pause line's mode", () => {
  const day = dayOf(BUDGET_WEEK, B40)!                                           // Wed 12:59: the builds' line at about 12 %
  const b = day.builds!
  const [own] = [b.base]                                                          // their use at the day's first hour: every height of theirs takes it off
  expect([b.line.map((piece) => piece.map(([x, y]) => [near(x), near(y)])), b.used[b.used.length - 1]![0], near(b.used[b.used.length - 1]![1] + own), b.dot[0], day.low])
    .toEqual([[[[near(day.from), near(day.from * 0.4 - own)], [near(day.to), near(day.to * 0.4 - own)]]], 31.58, 36.2, 31.58, 0])
  expect(dayOf(BUDGET_WEEK, { ...B40, gate_budget: undefined })!.builds).toBeNull()
  const blue = (d: typeof day) => count(dayPixels(d, PALETTES.dark.warning, PALETTES.dark, 96, CHART_ROWS), PALETTES.dark.blue)
  expect([blue(day) > 50, blue({ ...day, builds: null })]).toEqual([true, 0])
})

test('the gate in budget mode: no pause mark; the builds wait over their line, the week red; its words', () => {
  expect(gateOf({ ...B60, gate_held: false })).toEqual({ on: true, pause: null, pauses: false, waits: true })   // 36.2 over 19.2
  expect(gateOf({ ...B60, gate_held: false, gate_builds: 10, series: undefined }).waits).toBe(false)
  expect(gateOf({ ...B60, gate_free: true }).waits).toBe(false)
  expect([weekTone(B60), weekTone({ ...B60, gate_held: false, gate_builds: 10, series: undefined })]).toEqual(['error', 'warning'])
  expect(gateParts(B60, 'builds go on about Fri 13:20')).toEqual(['builds 36 % of their 60 %', 'builds go on about Fri 13:20', 'no pause from Sun 19:59'])
  expect(gateJson({ mode: 'budget', points: 35, gap: 5, budget: 40, keep: 20, keepDay: 8, rate: 5, start: 5, under: 5, pauseStart: 2, corner: 1,
    freeDay: 5, freeHour: 17 })).toBe('{"mode":"budget","points":35,"budget":40,"keep":20,"keep_day":8,"rate":5,"start":5,"under":5,"pause_start":2,"corner":1,"free_day":5,"free_hour":17}')
})

test("the card: the budget's row, its box and state (wrapped), you and PR Watch, the run-out, the calendar above, no pause last", () => {
  const shown = lines(B60, 100)
  const at = shown.indexOf('[chart]')
  expect(shown.slice(at - 2, at).map((t) => t.trim())).toEqual(['Fri 18:40', 'Fri 13:20'])
  expect(shown.slice(shown.indexOf('┃ calendar 32.0 % · resets Mon 07:59'))).toEqual(['┃ calendar 32.0 % · resets Mon 07:59', '',
    '┇ Builds may use their own budget ▾',
    BOX + 'of the week, spread evenly',
    '  builds used 36 % · their share by now: 19 % · 17 % over it',
    '  builds go on about Fri 13:20, in about 48 h, when their share reaches 36 %', '',
    '  your sessions 23 % · PR Watch 8 % · together 14 % a day · the gate never stops these', '',
    "┇ runs out about Fri 18:40 · at this week's pace", '',
    'no pause from Sun 19:59'])
  const b = board(BUDGET, 100, { pictures: true })
  expect(modeFace(b)).toBe('their own budget ▾')                                  // the choice first, then its box
  expect(find(must(b, 'w-usage'), 'gate-box')?.props?.props).toEqual({ points: 60, on: true, max: 100, bare: true })
  expect(runs(must(b, 'u-gate'))[0]).toEqual(['┇ ', 'permission'])               // blue, as their line
  expect(runs(must(b, 'u-out')).filter(([, c]) => c === 'error').map(([t]) => t)).toEqual(['┇ ', 'runs out', 'Fri 18:40'])
  expect(find(b, 'gap-box')).toBeUndefined()                                     // no resume line in this choice
})

const plain = (t: string) => t.split(KEEP).join(' ')
const text = (segs: Seg[]) => plain(segs.map((x) => ('t' in x ? x.t : '')).join(''))
const tones = (segs: Seg[]) => segs.flatMap((x) => ('t' in x && x.c && x.c !== 'inactive' ? [[plain(x.t), x.c, !!x.b]] : []))

test("the state: their use, their share by now, how far over it in red or under it in green; it wraps, the over or under kept whole", () => {
  expect([text(stateSegs(B60)), tones(stateSegs(B60))]).toEqual(['builds used 36 % · their share by now: 19 % · 17 % over it',
    [['19 %', 'permission', true], ['17 %', 'error', true], [' over it', 'error', false]]])
  expect(stateSegs(B60).filter((x) => 'b' in x && x.b).map((x) => plain(x.t))).toEqual(['36 %', '19 %', '17 %'])   // the numbers bold
  const under: Usage = { ...B60, gate_held: false, series: { ...BUDGET_WEEK, builds: [[0, 0], [31.58, 6]] } }
  expect([text(stateSegs(under)), tones(stateSegs(under)).slice(1)])
    .toEqual(['builds used 6 % · their share by now: 19 % · 13 % under it', [['13 %', 'success', true], [' under it', 'success', false]]])
  expect(text(stateSegs({ ...under, series: { ...BUDGET_WEEK, builds: [[0, 0], [31.58, 19.4]] } }))).toMatch(/: 19 % · just over it$/)
  expect(wrapSegs(stateSegs(B60), 50).map(text)).toEqual(['builds used 36 % · their share by now: 19 % ·', '17 % over it'])
  expect(wrapSegs(stateSegs(B60), 30).map(text)).toEqual(['builds used 36 % · their share', 'by now: 19 % · 17 % over it'])
  for (const w of [60, 40, 20]) for (const l of wrapSegs(stateSegs(B60), w)) expect(segsWidth(l)).toBeLessThanOrEqual(w)
  const rows = lines(under, 100)
  expect([rows.some((r) => r.trim().startsWith('builds go on')), find(board({ ...BUDGET, usage: under }, 100), 'u-back')]).toEqual([false, undefined])   // under: no third line
})

test("the time: when they go on, the hours, then why; in a narrow card under the controls, wrapped, never wider than the card", () => {
  const g = { time: 'Sun 20:00', hours: 101, share: 37.2, free: false }
  expect(text(goOnSegs(g))).toBe('builds go on about Sun 20:00, in about 101 h, when their share reaches 37 %')
  expect(text(goOnSegs({ ...g, free: true, share: null }))).toBe("builds go on about Sun 20:00, in about 101 h, when the week's last 12 h start")
  expect(tones(goOnSegs(g))).toEqual([['Sun 20:00', 'success', false]])
  const narrow = lines(B40, 60)                                                  // a narrow card, 56 inside: the box from column 2, the state wrapped
  const at = narrow.indexOf('┇ Builds may use their own budget ▾')
  expect(narrow.slice(at + 1, at + 6)).toEqual([' '.repeat(11) + 'of the week, spread evenly', '  builds used 36 % · their share by now: 13 % ·',
    '  23 % over it', '  builds go on about Sun 16:00, in about 99 h, when', '  their share reaches 36 %'])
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

test("the Bar view says nothing twice: only the run-out, the gate's rows under it say the share and the go-on", () => {
  const bar = board(BUDGET, 100, { pictures: true, chart: 'bar' })
  expect([said(must(bar, 'u-bar-words')), find(bar, 'u-bar-wait')]).toEqual(['runs out Fri 18:40', undefined])
  expect([said(must(board(BUDGET, 100), 'u-bar-words')), find(board(BUDGET, 100), 'u-bar-wait')]).toEqual(['runs out Fri 18:40', undefined])   // no pictures
  const calm = { ...BUDGET, usage: { ...B60, gate_held: false, series: { ...BUDGET_WEEK, builds: [[0, 0], [31.58, 6]] as [number, number][] } } }
  expect([find(board(calm, 100), 'u-bar-wait'), said(must(board(calm, 100), 'u-bar-words'))]).toEqual([undefined, 'runs out Thu 15:10'])
  const lasts = { ...BUDGET, usage: { ...B60, series: undefined } }               // no run-out said: no row, and no blank row before it
  const rows = inFlow(must(board(lasts, 100, { chart: 'bar' }), 'usage')).map((n) => n.props?.key)
  expect([rows.includes('u-bar-words'), rows.includes('u-gap-bar'), rows[rows.indexOf('week') + 1]]).toEqual([false, false, 'u-gap-week'])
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
  expect(cuts(lists, { ...u, gate_mode: 'whole', gate_on: false, gate_budget: undefined }).queue).toEqual([])   // the whole week: none
  expect(cuts(lists, { ...u, gate_budget: undefined, gate_points: 50, ...FLAT }).queue).toEqual([])   // the pause line's mode: far off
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
  expect(roomOf(world({ gate_mode: 'whole', gate_on: false, gate_budget: undefined }))).toBeNull()
  expect(roomOf(world({ week: 99 }))!.fits).toBe(false)                          // the week would pass 100 %
  const day = board(BUDGET, 100, { pictures: true, chart: 'day' })               // the Day view keeps working: the week's forecast
  expect([find(day, 'day-chart')?.type, said(must(day, 'u-day-pace'))]).toEqual(['Image', "At this week's usual pace, the week does not run out before 08:00."])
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
const waiting = (own = 5, next = true): BoardData => ({ ...SHIPPING,
  usage: { ...B40, week: 30, calendar: 10, pace: '20 % ahead', gate_held: true, gate_builds: own, gate_back: '', gate_opens: 'Sun 20:00',
    series: { ...WEEK, builds: [[0, 0], [5, 3], [10, own]] }, pace_line: LINE, week_unit: 10 },
  queue: { ...SHIPPING.queue!, next: [item('a', 10, { building: true }), ...(next ? [item('b', 8)] : [])], count: 2 },
  bugs: { ...BUGS_IDLE, queue: { ...BUGS_IDLE.queue!, next: [], count: 0 } } })
const timeOf = (n: Node | undefined, before: string) => new RegExp(before + '(\\w+ )?(\\d\\d:\\d\\d)').exec(said(n))?.[2]

test("one go-on time everywhere: the gate's row, the chart's ring and time and the Day view say when the next build fits", () => {
  const d = waiting()
  const day = board(d, 100, { pictures: true, chart: 'day' })
  expect(said(must(day, 'u-day-room'))).toBe("next build waits till Tue 12:33 · about 0.8 % · over the builds' line")
  expect(unwrapped(day, 'u-back')).toBe('  builds go on about Tue 12:33, in about 12 h, when their share reaches 7 %')
  expect(timeOf(must(day, 'u-back'), 'about ')).toBe(timeOf(must(day, 'u-day-room'), 'till '))   // the same, though it counts the build
  const week = board(d, 100, { pictures: true })
  expect([unwrapped(week, 'u-back'), said(must(week, 'u-times-0')).trim().split(/ +/)]).toEqual([unwrapped(day, 'u-back'), ['Tue', '12:33', 'Wed', '18:00']])
  const u = withNext(d.usage!, roomOf(d))
  expect(near(budgetPlan(u.series!, u)!.back![0])).toBe(17)                      // the ring there: 6.8 of 40 %, 28.56 h in
  expect(marksOf(u.series!, u).find((m) => m.kind === 'back')?.time).toBe('Tue 12:33')
  const late = waiting(39)                                                       // their line reaches 40.8 % only past the week's last 12 h
  const lateDay = board(late, 100, { pictures: true, chart: 'day' })
  expect([timeOf(must(lateDay, 'u-day-room'), 'till '), unwrapped(lateDay, 'u-back')])
    .toEqual(['20:00', "  builds go on about Sun 20:00, in about 139 h, when the week's last 12 h start"])
  const none = board(waiting(5, false), 100, { pictures: true })                 // no next build known: where their line reaches them
  expect(unwrapped(none, 'u-back')).toBe('  builds go on about Tue 05:00, in about 4 h, when their share reaches 5 %')
})

test('the box sets the budget up to 100, the dropdown picks the choice; gate.json follows, every number kept', async ($, on) => {
  const { calls, clock } = stubs(on, [BUDGET])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'gate-box' }))?.type).toBe('Client')
  const json = (mode: string, budget: number) => JSON.stringify({ mode, points: 35, budget, keep: 20, keep_day: 8, rate: 5, start: 5, under: 5, pause_start: 2, corner: 1, free_day: 5, free_hour: 17 })
  await ui.key({ key: 'up', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json('budget', 61)])
  for (const k of ['1', '0', '0', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json('budget', 100)])
  await pick(ui, 'u-gate-mode', 'calendar')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json('calendar', 100)])    // the calendar: the budget kept, not read
  await pick(ui, 'u-gate-mode', 'budget')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json('budget', 100)])      // back to the budget: it is still there
})
