// Where the week goes from now if builds keep coming (the maintainer, 2026-10-14: "worst case scenario is usage going
// straight up ... and then flatline until it reaches resume line, and then again up, zig-zagging, can we draw an
// estimate run out line based on that?", "instead of 90 degrees upward the highest usage rate of change we had this
// week", then "yes" to the median of the hours with use, then "maybe we should take 15 to 30 min": the median of the
// 15-minute steps with use): it climbs at this week's usual pace up to the pause line,
// waits there until the resume line reaches it, climbs again, and so on; in the week's last 12 h, or with the gate
// off, it climbs straight on. Where it reaches 100 % is where the week runs out (weekmarks.ts), and the Day view draws
// it in place of a straight pace (dayview.ts). While builds wait now, its first part is flat: where it ends builds go
// on (the maintainer, 2026-10-14: "will there be a thin green line from the usage line dot to the resume line? and a
// time estimate of how long will it take"). The pause and resume lines are curves (curve.ts). x in % of the week's time, y
// in % of the week used. Pure, no $.
import { heightAt, type At } from './chart.ts'
import { firstX, pauseY, shapeOf } from './curve.ts'
import { gateOf, ownMode, resumeOf } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'

const HOUR = 100 / 168                                 // an hour, in % of the week's time
const IN_USE = 0.05                                    // a step that used less, in % of the week an hour, is an idle one
const ON = 1e-7                                        // a number this near a line, in % of the week used, is on it (a search ends to 1e-9)
const STEP = 0.5                                       // x, in % of the week's time, between the points along a curve
const ON_LINE = 0.05                                   // a point this near the pause line, in % of the week used, is on it (the line
// is drawn in straight bits: at its corner the chord is this far off)

export type Zig = {
  rate: number                                         // the pace it climbs at, in % of the week an hour
  path: At[]                                           // from now: each turn, the last where it ends
  out: number | null                                   // where it reaches 100 %; null when not before the reset
  meets: number | null                                 // where it first reaches the pause line; null when it does not
  waits: boolean                                       // builds wait now: it starts flat
  back: At | null                                      // where that flat part ends: builds go on; null when they do not wait now
}

// A number of hours as the board says it: "under 1 h", "about 18 h"
export const aboutHours = (n: number) => (n < 1 ? 'under 1 h' : 'about ' + Math.round(n) + ' h')

// This week's usual pace: the median of its steps with use (usage.py --series: 15 minutes; one under half a step, the
// last to now, left out), in % of the week an hour; null with none
export function climbRate(s: Pick<WeekSeries, 'points'>): number | null {
  const rates: number[] = []
  const step = median(s.points.slice(1).map(([x], i) => x - s.points[i]![0])) ?? 0
  for (let i = 1; i < s.points.length; i++) {
    const [[x0, y0], [x1, y1]] = [s.points[i - 1]!, s.points[i]!]
    if (x1 - x0 > step / 2) rates.push((y1 - y0) / ((x1 - x0) / HOUR))
  }
  return median(rates.filter((r) => r > IN_USE))
}

// The middle one, or the mean of the middle two; null with none
function median(ns: number[]): number | null {
  const sorted = [...ns].sort((a, b) => a - b)
  const mid = Math.floor(sorted.length / 2)
  return !sorted.length ? null : sorted.length % 2 ? sorted[mid]! : (sorted[mid - 1]! + sorted[mid]!) / 2
}

// One turn of the zig-zag, in hours (the maintainer, 2026-10-14: "the pause length", "and maximum work ... length"):
// how long builds run from the resume line up to the pause line at this week's usual pace (null when that pace does
// not outrun the calendar), then how long they wait while the calendar climbs the gap; null with no gap, the resume
// line or the gate off, or no pace read
export function turnOf(s: WeekSeries, u: Usage): { run: number | null; wait: number } | null {
  const rate = climbRate(s)
  const gap = u.gate_points - resumeOf(u)
  if (rate == null || !gateOf(u).on || gap <= 0 || ownMode(u)) return null   // budget and rate mode: no pause line
  const calendar = (100 / (100 - s.from)) * HOUR       // the calendar's climb, in % of the week an hour
  return { run: rate > calendar ? gap / (rate - calendar) : null, wait: gap / calendar }
}

// The zig-zag from now; null with no pace read yet
export function zigzag(s: WeekSeries, u: Usage): Zig | null {
  const rate = climbRate(s)
  const first = s.points[s.points.length - 1]
  if (rate == null || !first) return null
  const k = rate / HOUR                                // % used per % of time
  const sh = shapeOf(u)
  const [pause, resume] = [u.gate_points, resumeOf(u)]
  const pauseL = (x: number) => pauseY(sh, s.from, x)                   // the pause line, and the resume line under it
  const resumeL = (x: number) => pauseY(sh, s.from, x, pause - resume)
  const on = gateOf(u).on && !ownMode(u)                     // budget and rate mode: the week holds nothing (budget.ts: the builds do)
  const holds = (x: number) => on && x < s.opens       // the gate holds before the week's last 12 h
  const reaches = (line: (x: number) => number, y: number, from: number) => firstX((x) => line(x) >= y - ON, from, 100) ?? Infinity   // where a line gets to y
  let [x, y] = first
  const path: At[] = [[x, y]]
  let held = holds(x) && (u.gate_held ? y > resumeL(x) + ON : y >= pauseL(x) - ON)
  const zig: Zig = { rate, path, out: null, meets: null, waits: held, back: null }
  for (let n = 0; n < 1000 && x < 100 && y < 100; n++) {
    if (held && holds(x)) {
      if (resume < pause) x = Math.min(reaches(resumeL, y, x), s.opens, 100)   // flat till the resume line
      else {                                           // no gap, or the resume line off: flat till the pause line, then on it
        const flat = Math.min(reaches(pauseL, y, x), s.opens, 100)
        if (flat > x + 1e-9) path.push([(x = flat), y])  // none where it meets the line: it sits on it already
        if (holds(x)) {                                // on it, along the curve to where it reaches 100 % or the last 12 h
          const end = Math.min(reaches(pauseL, 100, x), s.opens, 100)
          for (let t = x + STEP; t < end; t += STEP) path.push([t, pauseL(t)])
          x = end
          y = pauseL(x) >= 100 - ON ? 100 : pauseL(x)
        }
      }
      if (path[path.length - 1]![0] < x) path.push([x, y])
      held = false
      if (y >= 100) break
      continue
    }
    const hit = holds(x) ? firstX((t) => y + k * (t - x) >= pauseL(t) - ON, x, Math.min(s.opens, 100)) ?? Infinity : Infinity   // where it meets the pause line
    const full = x + (100 - y) / k                      // where it reaches 100 %
    const end = Math.min(full, hit >= x ? hit : Infinity, holds(x) ? s.opens : Infinity, 100)
    y = end === full ? 100 : end === hit ? pauseL(end) : y + k * (end - x)   // on the line where it meets it
    x = end
    path.push([x, y])
    if (end === hit) {
      held = true
      zig.meets ??= x
    }
  }
  if (y >= 100) zig.out = x
  const [p, q] = [path[0]!, path[1]]
  zig.back = zig.waits && q && q[0] > p[0] && q[1] === p[1] ? q : null
  return zig
}

// Whether its part from `a` to `b` rides `line` (the pause line: weekchart.ts's pauseLine, the Day view's line), both
// ends on it. Neither chart draws that part: it only repeats the amber line, in the week's tone over it (the
// maintainer, 2026-10-14, the resume line off: "I don't understand why are we still rendering the zig-zag with resume
// off, it looks like a red line over the pause")
export function rides(line: At[] | null, a: At, b: At) {
  if (!line) return false
  const off = ([x, y]: At) => Math.abs(y - heightAt(line, x))
  return off(a) < ON_LINE && off(b) < ON_LINE
}
