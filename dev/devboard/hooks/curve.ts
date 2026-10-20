// The builds' curve and the pause curve on the board: the twin of usage/curve.py (the maintainer, 2026-10-20: "starting
// slow ... and then gradually becoming parallel with the calendar line"; shape: mockups/usage-buildcurve), one fixture
// for both (tests/curvecases.json). x in % of the week's time, y in % of the week used; `from` is where the pace line
// starts (0, or a refill). Pure, no $.
import { DEFAULTS } from './reader/gatemode.ts'
import type { Usage } from './model.ts'

export const WEEK_MS = 168 * 3600 * 1000

// The curves' numbers: the builds' start (% a day), their line under the calendar (%), the pause line's start (times the
// calendar's pace), the corner (%), the free day (1 Monday to 7 Sunday) and hour; and the pause points
export type Shape = { start: number; under: number; pauseStart: number; corner: number; freeDay: number; freeHour: number; points: number }

type Numbers = Partial<Pick<Usage, 'gate_start' | 'gate_under' | 'gate_pause_start' | 'gate_corner' | 'gate_free_day' | 'gate_free_hour' | 'gate_points'>>
export const shapeOf = (u: Numbers): Shape => ({ start: u.gate_start ?? DEFAULTS.start, under: u.gate_under ?? DEFAULTS.under,
  pauseStart: u.gate_pause_start ?? DEFAULTS.pauseStart, corner: u.gate_corner ?? DEFAULTS.corner,
  freeDay: u.gate_free_day ?? DEFAULTS.freeDay, freeHour: u.gate_free_hour ?? DEFAULTS.freeHour, points: u.gate_points ?? 0 })

// The larger of a and b with a rounded corner of roundness r (the plain max for r of 0 or less)
export function softmax(a: number, b: number, r: number): number {
  if (r <= 0) return Math.max(a, b)
  const m = Math.max(a, b)                             // taken out first: exp() cannot overflow
  return m + r * Math.log(Math.exp((a - m) / r) + Math.exp((b - m) / r))
}
export const softmin = (a: number, b: number, r: number) => -softmax(-a, -b, r)

// What a picture of the curves depends on, for the keeper (chart.ts)
export const curveKey = (u: Numbers) => JSON.stringify(shapeOf(u))

// The calendar at x, % of the span from `from` to the reset
export const calAt = (from: number, x: number) => ((x - from) / (100 - from)) * 100

// The pause line where the calendar is at `cal` %, less `drop` (the resume line's), never under 0: the corner of the
// climb at `pauseStart` times the calendar and the calendar plus the points
export const pauseCal = (sh: Shape, cal: number, drop = 0) => Math.max(0, softmin(sh.pauseStart * cal, cal + sh.points, sh.corner) - drop)

// The same at x
export const pauseY = (sh: Shape, from: number, x: number, drop = 0) => pauseCal(sh, calAt(from, x), drop)

// The builds' line at x: 100 from `free` (null: never), else the corner of the climb at `start` a day and the calendar
// less `under`
export function buildsY(sh: Shape, from: number, x: number, free: number | null): number {
  if (free != null && x >= free) return 100
  return softmax((sh.start * 7 * (x - from)) / 100, calAt(from, x) - sh.under, sh.corner)   // 7 days in the week's 100 %
}

// The latest moment before `to` (ms) at the free hour of the free day, this Mac's time, in ms
export function freeMs(sh: Pick<Shape, 'freeDay' | 'freeHour'>, to: number): number {
  const end = new Date(to)
  const back = ((end.getDay() || 7) - sh.freeDay + 7) % 7
  const at = new Date(end.getFullYear(), end.getMonth(), end.getDate() - back, sh.freeHour)
  if (at.getTime() >= to) at.setDate(at.getDate() - 7)
  return at.getTime()
}

// Where the builds are free, x in % of the week, for a week that ends at `to` (ms)
export const freeX = (sh: Pick<Shape, 'freeDay' | 'freeHour'>, to: number) => ((freeMs(sh, to) - (to - WEEK_MS)) / WEEK_MS) * 100

// The first x from `lo` to `hi` where `test` is true, found by steps of 0.1 and then halving the step it turned in, to a
// billionth; null when it is true nowhere
export function firstX(test: (x: number) => boolean, lo: number, hi: number): number | null {
  if (test(lo)) return lo
  let [a, x] = [lo, lo]
  while (x < hi) {
    a = x
    x = Math.min(hi, x + 0.1)
    if (test(x)) {
      let [low, high] = [a, x]
      while (high - low > 1e-12) {
        const mid = (low + high) / 2
        if (test(mid)) high = mid
        else low = mid
      }
      return Math.round(high * 1e9) / 1e9                // to a billionth: 75, not 75.00000000000001
    }
  }
  return null
}
