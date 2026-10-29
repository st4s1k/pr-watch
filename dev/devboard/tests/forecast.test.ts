// The queues' fade: down the three queues, taken in turn, the items the 5-hour window will not reach under a dim line,
// those the week will not reach under a second, fainter; with the gate on a line where builds pause, saying when they
// go on, and the week's line only where the week really runs out; no line when everything fits.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { cuts, faintAt, limits, need, takes } from '../hooks/forecast.ts'
import { goOn, pauseAt } from '../hooks/gate.ts'
import { dayHm } from '../hooks/reader/clock.ts'
import { lengths, queueCuts } from '../hooks/lists.ts'
import type { BoardData, QueueItem, Usage } from '../hooks/model.ts'
import { PALETTES } from '../hooks/palette.ts'
import { FLAT, LONG, RUNNING } from './fixtures.ts'
import { board, drawBoard, findAll, must, said, shownAll } from './kit.tsx'

const item = (title: string, cost: number, more: Partial<QueueItem> = {}): QueueItem =>
  ({ n: 1, title, size: 'S', kind: 'bug', building: false, cost, ...more })
// 1 M units = 1 % of the window and 0.1 % of the week; the gate off unless asked, no resume line (gate.ts: builds go on
// at the pause line's own times)
const usage = (window: number, week: number, more: Partial<Usage> = {}): Usage => ({ window, window_resets: '03:50', week,
  week_resets: 'Mon 12 08:00', calendar: 50, pace: '', gate_points: 0, gate_on: false, gate_gap: 0, window_unit: 1, week_unit: 10, ...FLAT, ...more })
const none = { queue: [], bugs: [], testfix: [], tools: [], rust: [] }

test("an item's need: its cost; the one being built its cost less what it spent, at least a quarter of it", () => {
  expect(need(item('a', 4))).toBe(4)
  expect(need(item('a', 4, { building: true, spent: 1 }))).toBe(3)
  expect(need(item('a', 4, { building: true, spent: 9 }))).toBe(1)          // past its cost: a quarter more
  expect(need(item('a', 0))).toBe(0)
  expect(need(item('a', 2, { parts: { total: 5, shipped: 1 } }))).toBe(8)            // in parts: once for each part left
  expect(need(item('a', 4, { building: true, spent: 1, parts: { total: 3, shipped: 0 } }))).toBe(11)
})

test("an item's build time: its runner's usual one for each part left; the one being built its time left", () => {
  expect(takes(item('a', 4, { minutes: 30 }))).toBe(30)
  expect(takes(item('a', 4, { minutes: 30, parts: { total: 3, shipped: 1 } }))).toBe(60)
  expect(takes(item('a', 4, { building: true, minutes: 30, ran: 10 }))).toBe(20)
  expect(takes(item('a', 4, { building: true, minutes: 30, ran: 45 }))).toBe(0)   // past its usual time: ready any moment
  expect(takes(item('a', 4, { building: true, minutes: 30, ran: 10, parts: { total: 3, shipped: 0 } }))).toBe(80)
  expect(takes(item('a', 4))).toBe(0)                                         // no build to go by: it starts now
})

test('the three runners take their items in turn: the window line falls on the first item each one does not reach', () => {
  const lists = { queue: [item('A', 1), item('B', 1), item('C', 1)], bugs: [item('X', 1)], tools: [item('T', 1), item('U', 1)] }
  const found = cuts(lists, usage(96.5, 0))                                  // 3.5 left: A, X, T fit; B, U, C do not
  expect(found.queue).toEqual([{ at: 1, words: 'window resets 03:50 · ≈ 4 % left', faint: 'window' }])
  expect(found.bugs).toEqual([])                                             // X fits
  expect(found.tools.map((c) => c.at)).toEqual([1])
  const building = { ...lists, queue: [item('A', 4, { building: true, spent: 3 }), item('B', 1), item('C', 1)] }
  expect(cuts(building, usage(96.5, 0)).queue.map((c) => c.at)).toEqual([1])   // A still needs 1
})

test('both lines: the window first, dim; the week later, fainter; the window left out when the week comes first', () => {
  const lists = { ...none, queue: [1, 2, 3, 4, 5, 6].map((n) => item('I' + n, 2)) }
  const both = cuts(lists, usage(95, 99))                                     // 5 left of the window, 10 of the week
  expect(both.queue).toEqual([{ at: 2, words: 'window resets 03:50 · ≈ 5 % left', faint: 'window' },
    { at: 5, words: 'the week runs out here · resets Mon 08:00', faint: 'week' }])
  expect([0, 2, 4, 5].map((at) => faintAt(both.queue, at))).toEqual([null, 'window', 'window', 'week'])
  expect(cuts(lists, usage(95, 99.7)).queue).toEqual([{ at: 1, words: 'the week runs out here · resets Mon 08:00', faint: 'week' }])
})

test('no line when everything fits, when no cost is known, or with no calibration', () => {
  const lists = { ...none, bugs: [item('a', 2), item('b', 2)] }
  expect(cuts(lists, usage(10, 10))).toEqual(none)
  expect(cuts({ ...none, bugs: [item('a', 0)] }, usage(100, 100))).toEqual(none)
  expect(cuts(lists, { ...usage(99, 99), window_unit: undefined, week_unit: undefined })).toEqual(none)
  expect(cuts(lists, null)).toEqual(none)
})

test('no window open says "the window runs out here"; a stopped runner takes no turn, its list no line', () => {
  const lists = { ...none, queue: [item('a', 2), item('b', 2)] }
  expect(cuts(lists, usage(99, 0, { window_resets: 'none open' })).queue[0]!.words).toBe('the window runs out here · ≈ 1 % left')
  const d = (bugsRunning: boolean) => ({ runner: { running: true }, usage: usage(96, 0),
    queue: { next: [item('a', 2), item('b', 2)] }, bugs: { runner: { running: bugsRunning, state: 'x' }, queue: { next: [item('x', 2)] } } }) as unknown as BoardData
  expect(queueCuts(d(true)).queue.map((c) => c.at)).toEqual([1])            // a and x fit in 4; b does not
  expect(queueCuts(d(false))).toEqual({ ...none, queue: [] })               // without the bug runner, a and b fit
})

test('a runner paused by you takes no turn, as a stopped one; the no-network pause keeps its turns', () => {
  const d = (more: object) => ({ runner: { running: true }, usage: usage(96, 0),
    queue: { next: [item('a', 2), item('b', 2)] }, bugs: { runner: { running: true, state: 'running' }, queue: { next: [item('x', 2)] } },
    ...more }) as unknown as BoardData
  const off = queueCuts(d({ bugs: { runner: { running: false, state: 'off' }, queue: { next: [item('x', 2)] } } }))
  expect(queueCuts(d({ lane_pauses: { bugs: '01:43' } }))).toEqual(off)            // state/PAUSED-bugs: a and b fit
  expect(queueCuts(d({})).queue.map((c) => c.at)).toEqual([1])                     // resumed: x takes its turn again
  expect(queueCuts(d({ lane_pauses: { queue: '01:43' } }))).toEqual(none)          // the runner paused: no line, x fits
  expect(queueCuts(d({ pause: { by: 'you', since: '01:43', waiting_for: [] } }))).toEqual(none)   // state/PAUSED: all
  expect(queueCuts(d({ pause: { by: 'network', since: '01:43', waiting_for: ['GitHub'] } })).queue.map((c) => c.at)).toEqual([1])
})

test("a runner held by the usage gate has its pause line over its first item, with the gate's room time", () => {
  // the maintainer, 2026-10-20: "builds pause here · go on ≈ Tue 13:40" under item 3 while the runner was held before item 1
  const d = (more: object) => ({ runner: { running: true, paused: { until: '12:43', next_look: '12:13' } }, usage: usage(10, 10),
    queue: { next: [item('a', 2), item('b', 2), item('c', 2)] }, bugs: { runner: { running: true, state: 'running' }, queue: { next: [item('x', 2)] } },
    ...more }) as unknown as BoardData
  const held = queueCuts(d({}))
  expect(held.queue).toEqual([{ at: 0, words: 'builds pause here · go on ≈ 12:43', faint: 'week', gate: true }])
  expect(held.bugs).toEqual([])                                              // the bug runner is not held
  expect(queueCuts(d({ runner: { running: true } })).queue).toEqual([])      // not held: as before
})

test('a pause here takes its item and the ones after it out of their runner\'s turns: the other queues get the room', () => {
  // the maintainer, 2026-10-14: "manual pauses should affect that estimate"
  const d = (more: object) => ({ runner: { running: true }, usage: usage(96, 0),
    queue: { next: [item('a', 2), item('b', 2)] }, bugs: { runner: { running: true, state: 'running' }, queue: { next: [item('x', 2)] } },
    ...more }) as unknown as BoardData
  expect(queueCuts(d({})).queue.map((c) => c.at)).toEqual([1])                                  // a and x fit in 4; b does not
  const held = queueCuts(d({ pause_at: { bugs: 'x' } }))
  expect(held.queue).toEqual([])                                                                // x waits: a and b fit
  expect(held.bugs.map((c) => [c.at, c.pause])).toEqual([[0, true]])                            // its own pause line only
  expect(queueCuts(d({ pause_at: { queue: 'b' } })).queue.map((c) => [c.at, !!c.pause])).toEqual([[1, true]])   // b waits
})

test("with the gate on, a line where builds pause, not at the week's end; in its last 12 h the end again", () => {
  const gate = usage(0, 40, { gate_on: true, calendar: 41, gate_points: 1, gate_opens: 'Sun 20:00' })   // pauses at 42 %: 20 left
  expect(limits(gate).slice(1).map((l) => [l.room(0), l.gate, l.words(0)])).toEqual([[20, true, 'builds pause here · no pause from Sun 20:00'],
    [600, undefined, 'the week runs out here · resets Mon 08:00']])            // no pace line read: no time to go on
  const lists = { ...none, queue: [item('a', 10), item('b', 10), item('c', 10)] }
  expect(cuts(lists, { ...gate, window_unit: undefined }).queue).toEqual([{ at: 2, faint: 'week', gate: true,   // b's top at the line: it fits
    words: 'builds pause here · no pause from Sun 20:00' }])
  const waits = { ...gate, week: 45, window_unit: undefined }                 // past the pause: builds wait now
  const running = { ...none, queue: [item('A', 5, { building: true }), item('B', 5)], bugs: [item('X', 5)] }
  expect([cuts(running, waits).queue[0]!.at, cuts(running, waits).bugs[0]!.at]).toEqual([1, 0])   // the build in flight goes on
  expect(cuts(lists, { ...gate, window_unit: undefined, gate_free: true }).queue).toEqual([])
  expect(cuts(lists, { ...gate, window_unit: undefined, gate_on: false }).queue).toEqual([])
})

// The pace line of the week Mon 5 Oct 08:00 to Mon 12 Oct 08:00 (1 % of it is 1 h 40.8 min), read Tue 6 Oct 00:48:
// the calendar at 10 %
const LINE = { from: '2026-10-05T08:00:00', to: '2026-10-12T08:00:00', now: '2026-10-06T00:48:00' }
const at = (d: Date | null) => d && dayHm(d)

test('builds go on when the pause point climbs over what the items above and its own build cost: a time for each queue', () => {
  const u = usage(0, 10, { gate_on: true, calendar: 10, gate_points: 2, gate_opens: 'Sun 20:00', pace_line: LINE,
    window_unit: undefined })                                                // pauses at 12 %: 20 left
  const lists = { ...none, queue: [item('a', 10), item('b', 15)], bugs: [item('x', 10), item('y', 15)] }
  const found = cuts(lists, u)                                               // a, x start; b's top at 35, y's at 50 wait
  expect(found.queue).toEqual([{ at: 1, faint: 'week', gate: true, words: 'builds pause here · go on ≈ Tue 03:20' }])   // 13.5 % less 2
  expect(found.bugs).toEqual([{ at: 1, faint: 'week', gate: true, words: 'builds pause here · go on ≈ Tue 05:50' }])    // 15 % less 2
  expect(at(goOn(u, 12.5))).toBe('Tue 01:40')                                // 10.5 % of the week: Tue 01:38, to 10 minutes
  expect(at(goOn(u, 5))).toBe('Tue 00:50')                                   // passed already: not before the read
  expect(goOn(u, 95)).toBeNull()                                             // Sun 20:14: in the week's last 12 h
  expect(goOn({ ...u, pace_line: undefined }, 11)).toBeNull()
})

test("the pause point from the exact calendar of the pace line, as usage.py's gate: no pause line it would not make", () => {
  const exact = { ...LINE, now: '2026-10-06T01:28:00' }                    // the calendar at 10.4 %, usage.py says 10 %
  const u = usage(0, 10, { gate_on: true, calendar: 10, gate_points: 2, pace_line: exact, window_unit: undefined })
  const lists = { ...none, queue: [item('a', 18), item('b', 5)] }           // b's top at 12.3 %: under 12.4
  expect(cuts(lists, u).queue).toEqual([])
  expect(cuts(lists, { ...u, pace_line: undefined }).queue.map((c) => c.at)).toEqual([1])   // no pace line: 10 % + 2
})

test("the week's tenths count as the gate counts them: from 10.5 % builds go on 50 min later than from the 10 % shown", () => {
  const u = usage(0, 10, { gate_on: true, calendar: 10, gate_points: 2, gate_opens: 'Sun 20:00', pace_line: LINE,
    window_unit: undefined })                                                // pauses at 12 %
  const lists = { ...none, queue: [item('a', 10), item('b', 15)] }           // b's top 2.5 % over the week used
  const words = (more: Partial<Usage>) => cuts(lists, { ...u, ...more }).queue[0]?.words
  expect([words({}), words({ week_used: 10.5 })]).toEqual(['builds pause here · go on ≈ Tue 01:40',   // 12.5 % less 2
    'builds pause here · go on ≈ Tue 02:30'])                                // 13 % less 2
})

test('"no pause from" stays when the week\'s last 12 h come before the time builds would go on', () => {
  const late = { from: LINE.from, to: LINE.to, now: '2026-10-11T15:12:00' }   // Sun 15:12, the calendar at 90 %
  const u = usage(0, 88, { gate_on: true, calendar: 90, gate_points: 2, gate_opens: 'Sun 20:00', pace_line: late, window_unit: undefined })
  const words = (cost: number) => cuts({ ...none, queue: [item('a', 40), item('b', cost)] }, u).queue[0]!.words   // a fits
  expect(words(10)).toBe('builds pause here · go on ≈ Sun 16:50')           // b's top at 93 %, less 2: before the last 12 h
  expect(words(30)).toBe('builds pause here · no pause from Sun 20:00')      // at 95 %, less 2: Sun 20:14, past it
})

test('the pause line climbs while the items before one build: the screenshot\'s two L builds leave no line over the third', () => {
  const u = usage(0, 10, { gate_on: true, calendar: 10, gate_points: 2, pace_line: LINE, window_unit: undefined })   // 20 left now
  const lists = { ...none, queue: [item('A', 15, { size: 'L', building: true, minutes: 150, ran: 30 }),
    item('B', 5, { size: 'L', minutes: 150, parts: { total: 3, shipped: 0 } }), item('C', 5)] }
  expect(cuts(lists, u).queue).toEqual([])                                   // C starts in 9 h 30 min: the line at 17.7 %, C's top at 13.5 %
  const untimed = { ...none, queue: lists.queue.map((i) => ({ ...i, minutes: undefined })) }
  expect(cuts(untimed, u).queue.map((c) => c.at)).toEqual([2])               // started now, C would wait: 35 with it, 20 left
  expect(pauseAt(u, 0)).toBe(12)
  expect(Math.round(pauseAt(u, 100.8)! * 1000) / 1000).toBe(13)            // 1 % of the week later
  expect(pauseAt({ ...u, pace_line: undefined }, 600)).toBe(12)              // no pace line: the calendar now, as it stays
})

test('an item that does not fit under the line at its start gets it, its go-on time after that start; each runner keeps its own time', () => {
  const u = usage(0, 10, { gate_on: true, calendar: 10, gate_points: 2, pace_line: LINE, window_unit: undefined })
  const lists = { ...none, queue: [item('a', 20, { minutes: 60 }), item('b', 10, { minutes: 60 })] }
  expect(cuts(lists, u).queue).toEqual([{ at: 1, faint: 'week', gate: true,   // b starts Tue 01:48, its top at 13 %, the line at 12.6 %
    words: 'builds pause here · go on ≈ Tue 02:30' }])                       // the line at 13 %: Tue 02:29
  expect(at(goOn(u, 12.5, 120))).toBe('Tue 02:50')                           // the line there at Tue 01:38: not before the start
  const two = { ...none, queue: [item('A', 20, { minutes: 600 }), item('B', 1)], bugs: [item('X', 1, { minutes: 30 })] }
  const found = cuts(two, u)                                                 // X starts now, after A's 20: its top over the line
  expect([found.queue, found.bugs.map((c) => c.at)]).toEqual([[], [0]])     // B starts in 10 h: the line at 18 %, B's top at 12.2 %
})

test('the use before an item is what starts before it, in any runner, not what comes before it in turn', () => {
  const u = usage(0, 10, { gate_on: true, calendar: 10, gate_points: 2, pace_line: LINE, window_unit: undefined })   // 20 left now
  const slow = { ...none, queue: [item('A', 15, { building: true, minutes: 600 }), item('B', 10)],
    bugs: [item('X1', 3, { minutes: 30 }), item('X2', 3, { minutes: 30 })] }
  expect(cuts(slow, u)).toEqual(none)                                       // X2 starts in 30 min after 18 used, B 10 h later
  const big = { ...none, queue: [item('A', 5, { building: true, minutes: 61 }), item('B', 5)],
    bugs: [item('X1', 10, { minutes: 60 }), item('X2', 10)] }
  expect(cuts(big, u).queue).toEqual([{ at: 1, faint: 'week', gate: true,   // B starts a minute after X2: its top at 30, the line at 26
    words: 'builds pause here · go on ≈ Tue 02:30' }])
  expect(cuts(big, u).bugs).toEqual([])
})

test('an item built in parts: each part counts at its own start, as the gate counts it', () => {
  const u = usage(0, 9.5, { gate_on: true, calendar: 10, gate_points: 0, pace_line: LINE, window_unit: undefined })   // 5 left
  const A = item('A', 2, { building: true, spent: 1, minutes: 60, parts: { total: 3, shipped: 0 } })
  expect(cuts({ ...none, queue: [A], bugs: [item('x', 2)] }, u).bugs).toEqual([])   // x now: A's 1 left and its 2
  const untimed = { ...A, minutes: undefined }                               // no build time: A's parts all start now
  expect(cuts({ ...none, queue: [untimed], bugs: [item('x', 2)] }, u).bugs.map((c) => c.at)).toEqual([0])
})

test("an item that starts in the week's last 12 h gets no pause line: no pause then", () => {
  const late = { from: LINE.from, to: LINE.to, now: '2026-10-11T15:12:00' }   // Sun 15:12: the last 12 h from Sun 20:00
  const u = usage(0, 88, { gate_on: true, calendar: 90, gate_points: 2, gate_opens: 'Sun 20:00', pace_line: late, window_unit: undefined })
  const lists = (minutes: number) => ({ ...none, queue: [item('a', 40, { minutes }), item('b', 30)] })   // 40 left now
  expect(cuts(lists(300), u).queue).toEqual([])                              // b starts Sun 20:12
  expect(cuts(lists(240), u).queue[0]!.words).toBe('builds pause here · no pause from Sun 20:00')   // Sun 19:12, its top 95 % over 94.4
})

test("with the gate on, the week's line only over the first item 100 % of the week does not reach; none when all fits", () => {
  const u = usage(0, 40, { gate_on: true, calendar: 41, gate_points: 1, gate_opens: 'Sun 20:00', window_unit: undefined })
  const big = cuts({ ...none, queue: [10, 10, 300, 300, 15].map((c, n) => item('I' + n, c)) }, u)   // 20 to the pause, 600 to the end
  expect(big.queue).toEqual([{ at: 2, faint: 'week', gate: true, words: 'builds pause here · no pause from Sun 20:00' },
    { at: 3, faint: 'week', words: 'the week runs out here · resets Mon 08:00' }])
  expect([1, 2, 3, 4].map((n) => faintAt(big.queue, n))).toEqual([null, 'week', 'week', 'week'])
  expect(cuts({ ...none, queue: [10, 10, 30].map((c, n) => item('I' + n, c)) }, u).queue.map((c) => c.at)).toEqual([2])   // all fits
  expect(cuts({ ...none, queue: [item('a', 700), item('b', 5)] }, u).queue).toEqual([   // the week ends first: no pause line
    { at: 0, faint: 'week', words: 'the week runs out here · resets Mon 08:00' }])
  const both = cuts({ ...none, queue: [10, 10, 300, 300].map((c, n) => item('I' + n, c)) }, { ...u, window: 70, window_unit: 1 })
  expect(both.queue.map((c) => [c.at, c.faint])).toEqual([[2, 'week'], [3, 'week']])   // the window's at 2 too: left out
})

// The build Queue of LONG (10 items, S · bug), each costing 2, the window with 5 % left and the week with 1 %
const FADED: BoardData = { ...LONG, usage: usage(95, 99),
  queue: { ...LONG.queue!, next: LONG.queue!.next.map((i) => ({ ...i, cost: 2 })) } }

// Each Text of a row that says <words>: whether it is dim, and its colour (what is drawn hidden, a row's pause line
// shown under the pointer, left out)
const look = (row: ReturnType<typeof must>, words: RegExp) =>
  shownAll(row, 'Text').filter((t) => words.test(said(t))).map((t) => [t.props?.dimColor, t.props?.color])

test("the Queue card draws both lines as rows, the items under the window dim, under the week dim grey; the window's and the week's lines never amber", () => {
  for (const cols of [60, 140]) {
    const tree = board(FADED, cols, { tops: { queue: 0 } })
    expect(said(must(tree, 'queue2'))).toMatch(/^── window resets 03:50 · ≈ 5 % left ─+$/)
    expect(said(must(tree, 'queue3'))).toMatch(/^ 3  Item 3 +S · bug *$/)
    expect(look(must(tree, 'queue0'), /Item 1/)).toEqual([[undefined, undefined]])
    expect(look(must(tree, 'queue3'), /Item 3|S · bug/)).toEqual([[true, undefined], [true, undefined]])
    const week = board(FADED, cols, { tops: { queue: 6 } })
    expect(said(must(week, 'queue0'))).toMatch(/^── the week runs out here · resets Mon 08:00 ─+$/)
    expect(look(must(week, 'queue1'), /Item 6|S · bug/)).toEqual([[true, 'inactive'], [true, 'inactive']])
  }
  const paced = { ...FADED, usage: usage(0, 40, { gate_on: true, calendar: 41, gate_points: 1, gate_opens: 'Sun 20:00' }),
    queue: { ...FADED.queue!, next: FADED.queue!.next.map((i) => ({ ...i, cost: 10 })) } }   // 20 M units to the pause
  expect(said(must(board(paced, 140, { tops: { queue: 0 } }), 'queue2'))).toMatch(/^── builds pause here · no pause from Sun 20:00 ─+$/)
  const timed = { ...paced, usage: { ...paced.usage!, pace_line: { ...LINE, now: '2026-10-08T04:53:00' } } }   // the calendar at 41 %
  for (const cols of [60, 140]) expect(said(must(board(timed, cols, { tops: { queue: 0 } }), 'queue2'))).toMatch(/^── builds pause here · go on ≈ Thu 06:30 ─+$/)   // 42 %: Thu 06:34
  expect(lengths(FADED).queue.n).toBe(12)                                    // the two lines scroll with the items
  expect(lengths(RUNNING).queue.n).toBe(RUNNING.queue!.next.length)
  expect(lengths({ ...FADED, runner: { ...FADED.runner, running: false } }).queue.n).toBe(10)   // stopped: no line
})

// The build Queue of LONG with the window, the pause and the week's end in turn: 15 M units left in the window, 20 to the
// pause, 600 to the week's end
const THREE: BoardData = { ...LONG, usage: usage(85, 40, { gate_on: true, calendar: 41, gate_points: 1, gate_opens: 'Sun 20:00' }),
  queue: { ...LONG.queue!, next: LONG.queue!.next.map((i, n) => ({ ...i, cost: [10, 10, 300, 300][n] ?? 10 })) } }

test('the pause line is yellow, the window\'s and the week\'s dim, in each theme; the items under the pause keep their fade', () => {
  expect(queueCuts(THREE).queue.map((c) => [c.at, c.faint, c.gate])).toEqual([[1, 'window', undefined], [2, 'week', true],
    [3, 'week', undefined]])
  for (const palette of [PALETTES.dark, PALETTES.light]) {
    for (const cols of [60, 140]) {
      const tree = drawBoard(THREE, cols, { picks: { queue: '8' } }, '', palette).tree
      expect([1, 3, 5].map((n) => said(must(tree, 'queue' + n)).replace(/ ─+$/, ''))).toEqual(['── window resets 03:50 · ≈ 15 % left',
        '── builds pause here · no pause from Sun 20:00', '── the week runs out here · resets Mon 08:00'])
      expect(look(must(tree, 'queue3'), /builds pause here/)).toEqual([[undefined, 'warning']])
      expect(look(must(tree, 'queue1'), /window resets/)).toEqual([[true, undefined]])
      expect(look(must(tree, 'queue5'), /the week runs out/)).toEqual([[true, undefined]])
      expect(look(must(tree, 'queue4'), /Item 3|S · bug/)).toEqual([[true, 'inactive'], [true, 'inactive']])   // under the pause: faded
    }
  }
})

test('a queue whose runner is on the API credit or the cloud draws no week or window line; on the subscription it does', () => {
  const d = (source: string, more: object = {}) => ({ runner: { running: true }, usage: usage(96, 0), api_credit: true, cloud_on: true,
    settings: { bugs: { source: 'subscription' }, '': { source } }, queue: { next: [item('a', 2), item('b', 2)] },
    bugs: { runner: { running: true, state: 'running' }, queue: { next: [item('x', 2), item('y', 2)] } }, ...more }) as unknown as BoardData
  expect(queueCuts(d('api')).queue).toEqual([])
  expect(queueCuts(d('cloud')).queue).toEqual([])
  expect(queueCuts(d('api')).bugs.length).toBe(1)                                  // the subscription's runner keeps its line
  expect(queueCuts(d('subscription')).queue.length).toBe(1)
  expect(queueCuts(d('api', { api_credit: false })).queue.length).toBe(1)          // the switch off: it runs on the subscription
})
