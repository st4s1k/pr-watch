// The week chart's two marks and its midnights (the maintainer, 2026-10-14: "a vertical dash red line indicating where
// on the chart the weekly usage stops given the gate, and the estimated time", "a horizontal from my current usage, to
// the calendar line, indicating when the calendar will catch up with me"; then "put the time on the top of the vertical
// lines", "if times are too close/overlap show the next one to the right higher"). Runs out: where the pause line
// reaches 100 %, the week's end if builds use all the gate allows. Catches up: where the calendar reaches the week used
// now, if nothing more is used. Each time on a row above the chart, centred on its line. The days start at midnight,
// this Mac's, not at the reset's hour ("it's 1:28 Wed for me, not Tue"). x in % of the week's time, as weekchart.ts.
// Pure, no $.
import { scale, sizeOf } from './chart.ts'
import { gateOf, STEP_MS } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { dayHm, iso } from './reader/clock.ts'

const WEEK_MS = 7 * 24 * 3600 * 1000
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']

export type Mark = { kind: 'out' | 'meet'; x: number; time: string }
// A time on its row above the chart: its first column, its last and its mark
export type Placed = { start: number; end: number; mark: Mark }

const startOf = (s: Pick<WeekSeries, 'start'>) => iso(s.start)?.getTime() ?? null
const nowOf = (s: Pick<WeekSeries, 'points'>) => s.points[s.points.length - 1] ?? null

// Where the week runs out if builds use all the gate allows: where the pause line reaches 100 %; null with the gate
// off, when the week's last 12 h come first (nothing pauses then) or when that point is behind now
export function runsOut(s: WeekSeries, u: Usage): number | null {
  const now = nowOf(s)
  if (!now || !gateOf(u).on || u.gate_points >= 100) return null
  const x = s.from + ((100 - u.gate_points) / 100) * (100 - s.from)
  return x <= s.opens && x > now[0] ? x : null
}

// Where the calendar (the pace line) catches up with the week used now, if nothing more is used; null when it is not
// ahead
export function catchesUp(s: WeekSeries): number | null {
  const now = nowOf(s)
  if (!now) return null
  const x = Math.min(100, s.from + (now[1] / 100) * (100 - s.from))
  return x > now[0] ? x : null
}

// "Fri 12:50": the time at `x`, to the nearest 10 minutes
export const timeAt = (start: number, x: number) => dayHm(new Date(Math.round((start + (x / 100) * WEEK_MS) / STEP_MS) * STEP_MS))

// The marks the chart draws, each with its time; none when the week's start was not said
export function marksOf(s: WeekSeries, u: Usage): Mark[] {
  const start = startOf(s)
  if (start == null) return []
  const out = runsOut(s, u)
  const meet = catchesUp(s)
  return [...(out != null ? [{ kind: 'out' as const, x: out, time: timeAt(start, out) }] : []),
    ...(meet != null ? [{ kind: 'meet' as const, x: meet, time: timeAt(start, meet) }] : [])]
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
