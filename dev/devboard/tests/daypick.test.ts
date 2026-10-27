// Any day on the Usage card's week chart (the maintainer, 2026-10-21: "I want to be able to hover on a day of the week,
// and zoom in on day view for that day"): the pointer on a day lights its column and gives a box with its numbers, a
// click opens the Day view on it, from 0 at the day's first hour in three bands (builds, PR Watch, your sessions) with
// an hour strip, ‹ › walk the days; Day from the dropdown opens today.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CHART_ROWS, sizeOf } from '../hooks/chart.ts'
import { dayAt, dayOf, daysOffered, HOUR } from '../hooks/dayview.ts'
import type { BoardData, Usage, WeekSeries } from '../hooks/model.ts'
import { PALETTES } from '../hooks/palette.ts'
import { weekPixels } from '../hooks/weekchart.ts'
import { FLAT, SHIPPING } from './fixtures.ts'
import { board, find, findAll, must, opened, pick, said, stubs } from './kit.tsx'

const P = PALETTES.dark
const START = new Date(2026, 9, 12, 7, 59)                        // the week resets Monday 07:59: the days run 08:00 to 08:00
const OFF = 1 / 60                                                // the first day starts a minute in, at 08:00
const NAMES = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
// What each day adds, % of the week used: all, the builds, PR Watch (your sessions are the rest); an even course each hour
const DAYS: [number, number, number][] = [[11, 3, 2], [18.6, 4.4, 7.2], [7, 2, 1]]       // Mon, Tue, and Wed up to now (7 h of it)
const NOW_H = 24 * 2 + 7
const course = (pick: (d: [number, number, number]) => number): [number, number][] => Array.from({ length: NOW_H + 1 }, (_, k) => {
  let sum = 0
  for (let d = 0; d < DAYS.length; d++) sum += pick(DAYS[d]!) * Math.max(0, Math.min(k - d * 24, d === 2 ? 7 : 24)) / (d === 2 ? 7 : 24)
  return [(k + OFF) * HOUR, sum]
})
const series: WeekSeries = { points: course((d) => d[0]), builds: course((d) => d[1]), prwatch: course((d) => d[2]), from: 0, opens: 156 * HOUR, days: NAMES,
  start: START.toISOString() }
const WEEK: Usage = { ...SHIPPING.usage!, ...FLAT, week: 36.6, calendar: 33, pace: '3 % ahead', gate_points: 25, gate_on: true, gate_resume: false, series }
const DATA: BoardData = { ...SHIPPING, usage: WEEK }
const [MON, TUE, WED] = [0, 1, 2].map((d) => dayAt(START.getTime(), d))
const near = (a: number, b: number) => Math.abs(a - b) < 1e-6
const sure = <T>(v: T | null | undefined): T => {
  if (v == null) throw new Error('missing')
  return v
}
const tueOf = () => sure(dayOf(series, WEEK, null, TUE!.start))

test("the day starts at 0 at its first hour, its top is that day's all, its bands add up to it at every point", () => {
  const d = tueOf()
  expect([d.today, d.low, d.used[0], near(d.base, 11)]).toEqual([false, 0, [TUE!.from, 0], true])
  expect([near(d.used.at(-1)![1], 18.6), near(d.high, 18.6), d.used.at(-1)![0]]).toEqual([true, true, TUE!.to])
  const { bands, total } = sure(d.who)
  expect(bands.all.map(([x]) => x)).toEqual(bands.builds.map(([x]) => x))
  for (const [i, [, all]] of bands.all.entries()) {
    expect(bands.builds[i]![1]).toBeLessThanOrEqual(bands.prwatch[i]![1] + 1e-9)
    expect(bands.prwatch[i]![1]).toBeLessThanOrEqual(all + 1e-9)
  }
  expect([near(bands.builds.at(-1)![1], 4.4), near(bands.prwatch.at(-1)![1], 11.6), near(bands.all.at(-1)![1], 18.6)]).toEqual([true, true, true])
  expect([near(total.builds, 4.4), near(total.prwatch, 7.2), near(total.sessions, 7), near(total.all, 18.6)]).toEqual([true, true, true, true])
  const today = sure(dayOf(series, WEEK))                          // today starts at 0 too
  expect([today.today, today.used[0], today.base > 0]).toEqual([true, [WED!.from, 0], true])
})

test("the hour strip's hours add up to the day's row for each who; none past now", () => {
  const { hours, total, most } = sure(tueOf().who)
  for (const who of ['builds', 'prwatch', 'sessions', 'all'] as const) expect(near(hours.reduce((n, h) => n + h[who], 0), total[who])).toBe(true)
  expect([hours.length, near(most.all, 18.6 / 24), near(most.builds, 4.4 / 24)]).toEqual([24, true, true])
  const today = sure(sure(dayOf(series, WEEK)).who)
  expect([today.hours.slice(0, 7).every((h) => h.all > 0), today.hours.slice(8).every((h) => h.all === 0)]).toEqual([true, true])
  expect(dayOf({ ...series, prwatch: 3 }, WEEK, null, TUE!.start)?.who).toBeNull()     // an old number-only PR Watch: no bands
})

test('a pick of a day after now or a day not of this week gives today', () => {
  expect([dayOf(series, WEEK, null, WED!.start)?.today, dayOf(series, WEEK, null, TUE!.start + 1)?.today, dayOf(series, WEEK, null, null)?.today])
    .toEqual([true, true, true])
})

test('hover over Tue lights only its column and gives its numbers', () => {
  const columns = 140
  const [plain, lit] = [weekPixels(series, WEEK, P, columns, CHART_ROWS), weekPixels(series, WEEK, P, columns, CHART_ROWS, [TUE!.from, TUE!.to])]
  const { width } = sizeOf(columns, CHART_ROWS)
  const alpha = (px: { rgba: string }, x: number, y: number) => Uint8Array.from(atob(px.rgba), (c) => c.charCodeAt(0))[(y * width + x) * 4 + 3]
  const column = (day: number) => Math.round(((day + 0.5) / 7) * width)                       // the middle of a day, near the top
  expect([alpha(lit, column(1), 12) !== alpha(plain, column(1), 12), alpha(lit, column(2), 12) === alpha(plain, column(2), 12)]).toEqual([true, true])
  const b = board(DATA, 140, { pictures: true, dayHover: TUE!.start })
  expect(said(must(b, 'u-day-box-0'))).toMatch(/Tue 13 Oct {2}18\.6 % · 3\.8 % over the 14\.8 % allowed/)
  expect(said(must(b, 'u-day-box-1'))).toMatch(/builds 4\.4 % +▌ your sessions 7\.0 % +▌ PR Watch 7\.2 %/)
  expect(said(must(b, 'u-day-box-2'))).toBe('click: zoom in on Tue')
  expect(findAll(board(DATA, 140, { pictures: true }), 'Box').some((n) => String(n.props?.key).startsWith('u-day-box'))).toBe(false)
})

test('a click on Tue opens Day on Tue, kept in $.state; the pointer on it lights it', async ($, on) => {
  const kept: unknown[] = []
  on('state.set', ($, e, next) => {
    if (e.key === 'day') kept.push(e.value)
    return next(e)
  })
  stubs(on, [DATA], { term: 'ghostty' })
  const ui = await opened($, 140)
  const hit = sure(await ui.find({ key: 'hit-week' }))
  const days = (hit.props.props as { days: { left: number; right: number; start: number }[] }).days
  const tue = sure(days.find((d) => d.start === TUE!.start))
  expect(days.map((d) => d.start)).toEqual([MON, TUE, WED].map((d) => d!.start))          // Mon to today
  const x = Math.round((tue.left + tue.right) / 2)
  await ui.pointer({ type: 'move', x, y: 2, in: 'hit-week' })
  expect(await ui.find({ key: 'u-day-box-0' })).toBeDefined()
  await ui.pointer({ type: 'down', x, y: 2, button: 'left', in: 'hit-week' })
  expect([(await ui.find({ key: 'day-chart' }))?.type, await ui.find({ key: 'week-chart' })]).toEqual(['Image', undefined])
  expect((await ui.find({ key: 'u-day-nav' }))?.text).toMatch(/Tue 13 Oct, 08:00 to 08:00/)
  expect([!!(await ui.find({ key: 'u-day-prev' })), !!(await ui.find({ key: 'u-day-next' })), !!(await ui.find({ key: 'u-day-week' }))]).toEqual([true, true, true])
  expect(kept).toEqual([TUE!.start])
})

test("‹ and › stop at the week's first day and today", () => {
  const buttons = (day: number) => findAll(board(DATA, 140, { pictures: true, chart: 'day', day }), 'Button').map((b) => String(b.props?.key)).filter((k) => k.startsWith('u-day-'))
  expect([buttons(MON!.start), buttons(TUE!.start), buttons(WED!.start)])
    .toEqual([['u-day-next', 'u-day-week'], ['u-day-prev', 'u-day-next', 'u-day-week'], ['u-day-prev', 'u-day-week']])
  for (let cols = 60; cols <= 140; cols += 20) expect(findAll(board(DATA, cols, { pictures: true, chart: 'day', day: TUE!.start }), 'Button')
    .filter((b) => String(b.props?.key).startsWith('u-day-')).length).toBe(3)
})

test('Day from the dropdown opens today', async ($, on) => {
  stubs(on, [DATA], { term: 'ghostty' })
  const ui = await opened($, 140)
  const x = (d: { left: number; right: number }) => Math.round((d.left + d.right) / 2)
  const days = (sure(await ui.find({ key: 'hit-week' })).props.props as { days: { left: number; right: number }[] }).days
  await ui.pointer({ type: 'down', x: x(days[1]!), y: 2, button: 'left', in: 'hit-week' })
  expect((await ui.find({ key: 'u-day-nav' }))?.text).toMatch(/Tue 13 Oct/)
  await pick(ui, 'u-chart', 'week')
  await pick(ui, 'u-chart', 'day')
  expect((await ui.find({ key: 'u-day-nav' }))?.text).toMatch(/Wed 14 Oct/)
})

test('a day before a refill is not offered; at 60 columns no line of the Day view or the hover box is cut', () => {
  const after = { ...series, from: 30, points: series.points.filter(([x]) => x >= 30), builds: series.builds!.filter(([x]) => x >= 30), prwatch: (series.prwatch as [number, number][]).filter(([x]) => x >= 30) }
  expect(daysOffered(START.getTime(), 99, after.points[0]![0]).length).toBe(5)               // the used course starts at 30 % (Wed): Mon and Tue are not offered
  const u = { ...WEEK, series: after }
  expect([dayOf(after, u, null, MON!.start)?.today, dayOf(after, u, null, TUE!.start)?.today]).toEqual([true, true])
  expect(daysOffered(START.getTime(), 99).length).toBe(7)
  for (const key of ['u-day-nav', 'u-day-legend', 'u-day-who-5', 'u-day-who-6', 'u-day-box-0', 'u-day-box-1']) {
    for (const [chart, day, dayHover] of [['day', TUE!.start, undefined], ['week', undefined, TUE!.start]] as const) {
      const line = find(board(DATA, 60, { pictures: true, chart, day, dayHover }), key)
      if (line) expect([key, said(line).includes('…')]).toEqual([key, false])
    }
  }
})

test('a board started afresh draws the day kept in $.state', async ($, on) => {
  on('state.get', ($, e, next) => (e.key === 'chart' ? { value: { value: 'day', version: 1 } } : e.key === 'day' ? { value: { value: TUE!.start, version: 1 } } : next(e)) as never)
  stubs(on, [DATA], { term: 'ghostty' })
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'u-day-nav' }))?.text).toMatch(/Tue 13 Oct/)
})
