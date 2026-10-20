// The queues' pause line says when builds start to wait as well as when they go on (the maintainer, 2026-10-13: "y" to
// both times on it): "builds pause here from ≈ 02:10 · go on ≈ Tue 03:20", the from time the Day view's, one figure;
// "builds wait now" past the line; the go-on time alone when the zig-zag does not meet the line before it.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { dayOf, HOUR, waitOf } from '../hooks/dayview.ts'
import { cuts } from '../hooks/forecast.ts'
import type { BoardData, QueueItem, Usage, WeekSeries } from '../hooks/model.ts'
import { FLAT, LONG } from './fixtures.ts'
import { board, must, said } from './kit.tsx'

const item = (title: string, cost: number): QueueItem => ({ n: 1, title, size: 'S', kind: 'bug', building: false, cost })
const none = { queue: [], bugs: [], tools: [] }
// 1 M unit = 0.1 % of the week: a and x start, b's top 3.5 % over now (13.5 % less 2: Tue 03:20)
const lists = { ...none, queue: [item('a', 10), item('b', 15)], bugs: [item('x', 10), item('y', 15)] }
// The week Mon 5 Oct 08:00 to Mon 12 Oct 08:00, read Tue 6 Oct 00:48: 16.8 h in, the calendar at 10 %
const LINE = { from: '2026-10-05T08:00:00', to: '2026-10-12T08:00:00', now: '2026-10-06T00:48:00' }
// The week hour by hour up to <hours> in, <now> % used then, climbing <rate> % an hour before (this week's usual pace)
const series = (now: number, rate = 2, hours = 16.8): WeekSeries => ({
  points: [...Array.from({ length: Math.floor(hours) + 1 }, (_, k) => k), hours].map((h) => [h * HOUR, Math.max(0, now - (hours - h) * rate)]),
  from: 0, opens: 156 * HOUR, days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], start: LINE.from })
// The gate on, builds pause 2 points over the calendar, no resume line
const usage = (s: WeekSeries | undefined, week = 10): Usage => ({ window: 0, window_resets: '03:50', week, week_resets: 'Mon 12 08:00',
  calendar: 10, pace: '', gate_points: 2, gate_on: true, gate_gap: 0, gate_opens: 'Sun 20:00', pace_line: LINE, week_unit: 10, ...FLAT,
  ...(s ? { series: s } : {}) })
const words = (u: Usage, l = lists) => cuts(l, u).queue.map((c) => c.words)
const hm = (ms: number) => new Date(ms).toTimeString().slice(0, 5)

test("a queue's line says the Day view's time builds start to wait, then its own go-on time", () => {
  const u = usage(series(10))                                             // 2 % an hour meets the line at 12.4 %: 02:13
  expect(words(u)).toEqual(['builds pause here from ≈ 02:10 · go on ≈ Tue 03:20'])
  const day = dayOf(u.series!, u)!
  expect([hm(day.at!), day.turn!.pause, waitOf(u.series!, u)!.at]).toEqual(['02:10', day.at, day.at])   // one figure
  expect(cuts(lists, u).queue[0]!.short).toBe('builds pause here · go on ≈ Tue 03:20')
})

test('past the line now, builds wait now; with no meeting point before they go on, the go-on time alone', () => {
  expect(words(usage(series(13), 13))).toEqual(['builds wait now · go on ≈ Tue 04:10'])   // 13 % over 12: a's top at 14 %
  expect(words(usage(series(10, 0.3)))).toEqual(['builds pause here · go on ≈ Tue 03:20'])   // slower than the calendar
  expect(words(usage(series(10, 0.9)))).toEqual(['builds pause here · go on ≈ Tue 03:20'])   // meets it Tue 07:20
  expect(words(usage(undefined))).toEqual(['builds pause here · go on ≈ Tue 03:20'])          // no series read
  expect(words(usage({ ...series(10), start: undefined }))).toEqual(['builds pause here · go on ≈ Tue 03:20'])
  expect(cuts(lists, usage(series(13), 13)).queue[0]!.short).toBeUndefined()
})

test('the from time says its day when it is not today; a narrow card drops it before the go-on time', () => {
  const late = { ...LINE, now: '2026-10-05T23:00:00' }                    // Mon 23:00: 15 h in, the line at 10.9 %
  const u = { ...usage(series(9, 2, 15), 9), calendar: 9, pace_line: late }
  const big = { ...none, queue: [item('a', 10), item('b', 40)] }          // b's top at 14 %: goes on Tue 04:10
  const cut = cuts(big, u).queue[0]!
  expect([cut.words, cut.short]).toEqual(['builds pause here from ≈ Tue 00:20 · go on ≈ Tue 04:10',   // 1 h 22 min on
    'builds pause here · go on ≈ Tue 04:10'])
  const next = LONG.queue!.next.slice(0, 2).map((i, n) => ({ ...i, cost: [10, 40][n]! }))
  const data: BoardData = { ...LONG, usage: u, queue: { ...LONG.queue!, next } }
  const line = (cols: number) => said(must(board(data, cols, { tops: { queue: 0 } }), 'queue1')).replace(/ ─+$/, '')
  expect([line(60), line(140)]).toEqual(['── builds pause here · go on ≈ Tue 04:10',
    '── builds pause here from ≈ Tue 00:20 · go on ≈ Tue 04:10'])
})
