// The week chart's two marks and its midnights (the maintainer, 2026-10-14: "a vertical dash red line indicating where
// on the chart the weekly usage stops given the gate, and the estimated time", "a horizontal from my current usage, to
// the calendar line, indicating when the calendar will catch up with me"; then "put the time on the top of the vertical
// lines", "if times are too close/overlap show the next one to the right higher"). Runs out: where the zig-zag reaches
// 100 % (zigzag.ts: this week's usual pace, waiting at each pause). Catches up: where the calendar reaches the week used
// now, if nothing more is used; not shown when it comes after the run-out (marksOf). Goes on: while builds wait now, where they go on again (where the zig-zag's first flat
// part ends; the maintainer, 2026-10-14: "a time estimate of how long will it take"). Each time on a row above the
// chart, centred on its line. The days start at midnight,
// this Mac's, not at the reset's hour ("it's 1:28 Wed for me, not Tue"). In budget mode (budget.ts) the week runs out
// where its forecast reaches 100 %, builds go on where their own line reaches their use, and no catch-up. x in % of the
// week's time, as weekchart.ts. Pure, no $.
import { budgetPlan, weekPath } from './budget.ts'
import { scale, sizeOf } from './chart.ts'
import { budgetOf, STEP_MS } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { dayHm, hm, iso, midnight } from './reader/clock.ts'
import { zigzag } from './zigzag.ts'

const WEEK_MS = 7 * 24 * 3600 * 1000
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']

export type Mark = { kind: 'out' | 'meet' | 'back'; x: number; time: string }
// A time on its row above the chart: its first column, its last and its mark
export type Placed = { start: number; end: number; mark: Mark }

const startOf = (s: Pick<WeekSeries, 'start'>) => iso(s.start)?.getTime() ?? null
const nowOf = (s: Pick<WeekSeries, 'points'>) => s.points[s.points.length - 1] ?? null

// Where the week runs out: where the zig-zag reaches 100 %; null when not before the reset, already out, or with no
// pace read
export function runsOut(s: WeekSeries, u: Usage): number | null {
  const now = nowOf(s)
  const out = weekPath(s, u)?.out ?? null
  return now && out != null && out > now[0] ? out : null
}

// Where the calendar (the pace line) catches up with the week used now, if nothing more is used; null when it is not
// ahead
export function catchesUp(s: WeekSeries): number | null {
  const now = nowOf(s)
  if (!now) return null
  const x = Math.min(100, s.from + (now[1] / 100) * (100 - s.from))
  return x > now[0] ? x : null
}

// Where builds go on after the wait that holds now (zigzag.ts: where its flat part ends; budget mode: budget.ts, the
// next build's room as usage.py's gate says it, to the minute), its time, the same without its day when it is today's
// (`when`), how many hours from now, and in budget mode their line there (`share`) or that only the week's last 12 h
// let them (`free`); null when builds do not wait now, with no pace read or when the week's start was not said
export type GoesOn = { x: number; y: number; time: string; when: string; hours: number; share: number | null; free: boolean }
export function goesOn(s: WeekSeries, u: Usage): GoesOn | null {
  const plan = budgetOf(u) != null ? budgetPlan(s, u) : null
  const [start, now, back] = [startOf(s), nowOf(s), plan ? plan.back : zigzag(s, u)?.back]
  if (start == null || !now || !back) return null
  const at = plan?.at != null ? new Date(plan.at) : stepAt(start, back[0])
  return { x: back[0], y: back[1], time: dayHm(at), when: saidFrom(at, start, now[0]), hours: ((back[0] - now[0]) / 100) * 168,
    share: plan?.share ?? null, free: !!plan?.free }
}

// The time at `x`, to the nearest 10 minutes
const stepAt = (start: number, x: number) => new Date(Math.round((start + (x / 100) * WEEK_MS) / STEP_MS) * STEP_MS)
// "Fri 12:50": the time at `x`
export const timeAt = (start: number, x: number) => dayHm(stepAt(start, x))
// "20:30" on the day of `now`, else "Thu 07:50": the time at `x` as said at `now` (both in % of the week's time)
export const timeFrom = (start: number, x: number, now: number) => saidFrom(stepAt(start, x), start, now)
function saidFrom(at: Date, start: number, now: number) {
  return midnight(at).getTime() === midnight(new Date(start + (now / 100) * WEEK_MS)).getTime() ? hm(at) : dayHm(at)
}

// The marks the chart draws, each with its time: where the week runs out, where the calendar catches up, where builds
// go on; none when the week's start was not said. No catch-up after the run-out: the chart, the card's legend and the
// Bar view's words all leave it out (the maintainer, 2026-10-14, on "runs out Fri 21:10 · catches up Sat 01:10": "maybe
// don't show when it catches up if it is after it runs out")
export function marksOf(s: WeekSeries, u: Usage): Mark[] {
  const start = startOf(s)
  if (start == null) return []
  const out = runsOut(s, u)
  const up = budgetOf(u) == null ? catchesUp(s) : null   // budget mode: no catch-up (mockups/usage-builds-budget "A")
  const meet = up != null && (out == null || up <= out) ? up : null
  const back = goesOn(s, u)
  return [...(out != null ? [{ kind: 'out' as const, x: out, time: timeAt(start, out) }] : []),
    ...(meet != null ? [{ kind: 'meet' as const, x: meet, time: timeAt(start, meet) }] : []),
    ...(back ? [{ kind: 'back' as const, x: back.x, time: back.time }] : [])]
}

// Each midnight of this Mac's clock within the week, in % of its time; null when the week's start was not said
export function midnights(s: Pick<WeekSeries, 'start'>): number[] | null {
  const start = startOf(s)
  if (start == null) return null
  const at = new Date(start)
  const out: number[] = []
  for (let d = 1; ; d++) {
    const t = new Date(at.getFullYear(), at.getMonth(), at.getDate() + d).getTime()
    if (t >= start + WEEK_MS) return out
    out.push(((t - start) / WEEK_MS) * 100)
  }
}

// The days as the row under the chart names them: where each starts (the week's start, then each midnight) and its
// name; null when the week's start was not said
export function daysOf(s: Pick<WeekSeries, 'start'>): { at: number[]; names: string[] } | null {
  const start = startOf(s)
  const mid = midnights(s)
  if (start == null || !mid) return null
  const at = [0, ...mid]
  return { at, names: at.map((x) => DAYS[new Date(start + (x / 100) * WEEK_MS).getDay()]!) }
}

// The column of the chart, `columns` wide, where `x` lands (as the picture draws it, chart.ts)
export function columnOf(x: number, columns: number, rows: number) {
  const { width, height } = sizeOf(columns, rows)
  return Math.min(columns - 1, Math.floor((scale(width, height, [0, 100], [0, 100])([x, 0])[0] / width) * columns))
}

// The times on rows above the chart, the top row first: each centred on its line's column within the chart, left to
// right, on the lowest row where it keeps a column clear of the others
export function timeRows(marks: Mark[], columns: number, rows: number): Placed[][] {
  const placed: Placed[][] = []
  for (const mark of [...marks].sort((a, b) => a.x - b.x)) {
    const n = mark.time.length
    const start = Math.max(0, Math.min(columns - n, columnOf(mark.x, columns, rows) - Math.floor(n / 2)))
    const row = placed.find((r) => r.every((o) => start > o.end + 1))
    const p = { start, end: start + n - 1, mark }
    if (row) row.push(p)
    else placed.push([p])
  }
  return placed.reverse()
}
