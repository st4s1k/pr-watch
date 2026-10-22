// The builds' curve and the pause curve (the maintainer, 2026-10-20: "starting slow ... and then gradually becoming
// parallel with the calendar line", "the transition from angle to parallel could be smooth", "can we make smoothness
// configurable as well"; shape: mockups/usage-buildcurve). Pure: budget.ts and usage.ts give it the numbers.
//
// The builds' line starts at 0, climbs at "start" % a day, and turns into the calendar less "under" %; the pause line
// starts at 0, climbs "pause_start" times the calendar's pace, and turns into the calendar plus the points. Each turn is a
// rounded corner (softmax, softmin) of roundness "corner" %; a corner of 0 is the plain max or min. From the free moment
// to the reset the builds' line is 100: they may use everything left. The board draws them with its twin,
// devboard/hooks/curve.ts (its softmax and softmin are these); here the moments are microseconds, as usage.ts counts.
import { softmax, softmin } from '../devboard/hooks/curve.ts'
import { pyMax, secondsUs, seconds } from './py.ts'

export { softmax, softmin }

// The builds' curve: its start (at0) and reset, its slope at the start (perSec, % a second), % under the calendar, the
// corner, and the moment the builds are free (null: never). end is null, as a Line's "at the reset" (budget.gate())
export type Curve = { at0: number; reset: number; perSec: number; under: number; corner: number; free: number | null; end: null }

export const isCurve = (line: { end: number | null }): line is Curve => 'reset' in line

// The calendar at `at`, % of the span from `at0` to `reset`
export const calendar = (at0: number, reset: number, at: number) => (seconds(at - at0) / seconds(reset - at0)) * 100

// The latest moment before `reset` at `hour` o'clock on `day` (1 Monday to 7 Sunday), this Mac's time
export function freeFrom(day: number, hour: number, reset: number): number {
  const end = new Date(Math.floor(reset / 1000))
  const back = ((((end.getDay() || 7) - day) % 7) + 7) % 7
  const moment = new Date(end.getFullYear(), end.getMonth(), end.getDate() - back, hour)
  let at = moment.getTime() * 1000
  if (at >= reset) at = new Date(end.getFullYear(), end.getMonth(), end.getDate() - back - 7, hour).getTime() * 1000
  return at
}

// The builds' line at `at`, % of the week: 100 from the free moment, else the corner of the start's climb and the
// calendar less `under`
export function buildsAt(c: Curve, at: number): number {
  if (c.free !== null && at >= c.free) return 100.0
  const climb = c.perSec * seconds(at - c.at0)
  return softmax(climb, calendar(c.at0, c.reset, at) - c.under, c.corner)
}

// The pause line where the calendar is at `cal` %: the corner of the climb at `start` times the calendar and the
// calendar plus `points`, less `drop` (the resume line's), never under 0
export const pauseAt = (cal: number, points: number, drop: number, start: number, corner: number) =>
  pyMax(0.0, softmin(start * cal, cal + points, corner) - drop)

// The first moment from `lo` to `hi` where the rising `test` is true, to a hundredth of a second; null when it is not
// true at `hi`
export function first(test: (at: number) => boolean, lo: number, hi: number): number | null {
  if (!test(hi)) return null
  let [low, high] = [0.0, seconds(hi - lo)]
  while (high - low > 0.01) {
    const mid = (low + high) / 2
    if (test(lo + secondsUs(mid))) high = mid
    else low = mid
  }
  return lo + secondsUs(high)
}
