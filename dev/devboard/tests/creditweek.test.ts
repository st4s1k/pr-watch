// The Usage card's API credit spending (the maintainer, 2026-10-24: "gotta visualize cloud or api usage in chart
// somehow"; mockup B): blue $ bars one per hour on the week chart's own axis, "API credit  $1.80 this week · $40.10 since
// on · Billing ↗" under it, and on the one-row bar a CREDIT row, one block a day. Nothing when the switch is off and
// nothing was spent this week.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { dayBlocks, hoursOf, shows, weekSpent, weekStartOf } from '../hooks/creditweek.ts'
import { WEEK_MS } from '../hooks/curve.ts'
import type { ApiCredit, Usage, WeekSeries } from '../hooks/model.ts'
import { RUNNING, SHIPPING } from './fixtures.ts'
import { board, find, fits, must, said } from './kit.tsx'
import type { Node } from '../hooks/layout.ts'

const START = new Date(2026, 9, 19)                                   // Monday 00:00, this Mac's
const at = (h: number, m = 0) => new Date(2026, 9, 19, h, m).getTime()
const SERIES: WeekSeries = { points: [[10, 2], [20, 10]], from: 0, opens: 92.86, start: START.toISOString(), days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] }
const CALM: Usage = { ...SHIPPING.usage!, series: SERIES }                // behind the calendar: the board draws it as one row
const USAGE: Usage = { ...CALM, week: 44, calendar: 28, pace: '16 % ahead' }   // ahead: the card
const CREDIT: ApiCredit = { spent: 40.1, used_up: '', sessions: [{ at: at(10), usd: 0.5 }, { at: at(10, 30), usd: 0.3 }, { at: at(14), usd: 1 }] }
const NONE: ApiCredit = { spent: 40.1, used_up: '', sessions: [] }
const x = (hour: number) => (hour * 3600000) / WEEK_MS * 100

test('three sessions at 10:00, 10:30 and 14:00 make bars of $0.80 at 10 and $1.00 at 14, and "$1.80 this week"', () => {
  const hours = hoursOf(CREDIT, START.getTime())
  expect(hours.map((b) => b.usd)).toEqual([0.8, 1])
  expect(hours.map((b) => Math.round(b.x * 1e6))).toEqual([x(10), x(14)].map((n) => Math.round(n * 1e6)))
  expect(Math.round(weekSpent(CREDIT, START.getTime()) * 100)).toBe(180)
  const d = board({ ...RUNNING, usage: USAGE, api_credit: true, credit: CREDIT }, 100, { pictures: true })
  expect(said(must(d, 'u-credit'))).toMatch(/^API credit +\$1\.80 this week · \$40\.10 since on · Billing ↗$/)
  expect(said(must(d, 'u-credit-scale'))).toBe('$ an hour, tallest $1.00')
  expect(find(d, 'credit-chart')).toBeDefined()
})

test('switch off and nothing spent this week: no bars, no lines; off with spending this week still shows it', () => {
  for (const ui of [{ pictures: true }, {}]) {
    const d = board({ ...RUNNING, usage: USAGE, api_credit: false, credit: NONE }, 100, ui)
    for (const key of ['u-credit', 'u-credit-scale', 'credit-chart', 'credit']) expect(find(d, key)).toBeUndefined()
  }
  const old: ApiCredit = { ...NONE, sessions: [{ at: new Date(2026, 9, 12, 10).getTime(), usd: 3 }] }   // the week before
  expect(shows(false, old, START.getTime())).toBe(false)
  expect(shows(true, NONE, START.getTime())).toBe(true)
  expect(shows(false, CREDIT, START.getTime())).toBe(true)
  expect(shows(true, CREDIT, null)).toBe(false)
})

test('the one-row bar: a CREDIT row with one block a day, the same words after it; it fits from 60 to 140 columns', () => {
  const d = board({ ...RUNNING, usage: CALM, api_credit: true, credit: CREDIT }, 80, { folded: ['usage-calm'] })   // Usage folded: its credit row under it
  const row = said(must(d, 'credit'))
  expect(row.startsWith('CREDIT')).toBe(true)
  expect(row.match(/[▁▂▃▄▅▆▇█]/g)).toHaveLength(7)
  expect(row).toMatch(/█▁▁▁▁▁▁ +API credit/)
  expect(dayBlocks([0, 0, 0, 0, 0, 0, 0])).toBe('▁▁▁▁▁▁▁')
  for (const usage of [USAGE, CALM]) {
    for (const cols of [60, 80, 100, 140]) fits(board({ ...RUNNING, usage, api_credit: true, credit: CREDIT }, cols, { pictures: true, folded: ['usage-calm'] }), cols)
  }
})

test('the credit row lies under the folded calm card only, never twice; the open card fits from 60 to 140 columns', () => {
  const d = { ...RUNNING, usage: CALM, api_credit: true, credit: CREDIT }
  for (const cols of [80, 140]) {
    expect([cols, !!find(board(d, cols, { folded: ['usage-calm'] }), 'credit')]).toEqual([cols, true])
    expect([cols, !!find(board(d, cols), 'credit')]).toEqual([cols, false])
  }
  for (const cols of [60, 80, 140]) fits(board(d, cols, { pictures: true }), cols)
})

test('the week starts where the hours say, else a week before the calendar ends; a session at the edges counts only inside', () => {
  expect(weekStartOf({ ...USAGE, series: undefined, pace_line: { from: '', to: new Date(START.getTime() + WEEK_MS).toISOString(), now: '' } })).toBe(START.getTime())
  expect(weekStartOf({ ...USAGE, series: undefined })).toBeNull()
  const edge: ApiCredit = { ...NONE, sessions: [{ at: START.getTime() - 1, usd: 1 }, { at: START.getTime(), usd: 2 }, { at: START.getTime() + WEEK_MS, usd: 4 }] }
  expect(weekSpent(edge, START.getTime())).toBe(2)
  expect(hoursOf(edge, START.getTime())).toEqual([{ x: 0, usd: 2 }])
})

test('two hours stay two bars, whatever the clock does', () => {
  const hour = 3600000
  const two: ApiCredit = { ...NONE, sessions: [{ at: START.getTime() + 5 * hour + 1800000, usd: 1 }, { at: START.getTime() + 6 * hour + 1800000, usd: 2 }] }
  expect(hoursOf(two, START.getTime()).map((h) => h.usd)).toEqual([1, 2])
})

test('no hour with spending: the words, no bars picture and no "$ an hour" line', () => {
  const d = board({ ...RUNNING, usage: USAGE, api_credit: true, credit: NONE }, 100, { pictures: true })
  expect(find(d, 'credit-chart')).toBeUndefined()
  expect(find(d, 'u-credit-scale')).toBeUndefined()
  expect(said(must(d, 'u-credit'))).toMatch(/\$0\.00 this week/)
})

test("the card's Bar view and Day view say the words; the Bar view has the day blocks too", () => {
  const bar = board({ ...RUNNING, usage: USAGE, api_credit: true, credit: CREDIT }, 140, { pictures: true, chart: 'bar' })
  expect(said(must(bar, 'u-credit'))).toMatch(/^CREDIT +[▁▂▃▄▅▆▇█]{7} +API credit +\$1\.80 this week/)
  const day = board({ ...RUNNING, usage: USAGE, api_credit: true, credit: CREDIT }, 140, { pictures: true, chart: 'day' })
  expect(said(must(day, 'u-credit'))).toMatch(/^API credit +\$1\.80 this week/)
})

test('the week picture is in the flow of its box; only the hit layer is overlaid (no ghost pixels when the card moves)', () => {
  const box = must(board({ ...RUNNING, usage: USAGE }, 100, { pictures: true }), 'week-pic')
  const kids = box.children as Node[]
  expect(kids.map((k) => [k.type, k.props?.position ?? null])).toEqual([['Image', null], ['Box', 'absolute']])
})
