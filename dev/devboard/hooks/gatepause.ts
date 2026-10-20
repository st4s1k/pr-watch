// When builds pause and go on, by the pause curve (curve.ts; the maintainer, 2026-10-20: "for the pause line the same ...
// starting slow and then gradually becoming parallel"). Split from gate.ts, which re-exports it. x in % of the week's
// time, y in % of the week used. Pure, no $.
import { firstX, pauseCal, pauseY, shapeOf, WEEK_MS } from './curve.ts'
import { FREE_MS, aheadOf, behindOf, lineOf, paceMs, resumeOf, STEP_MS, type Resume } from './gate.ts'
import type { Usage } from './model.ts'

type Read = Resume & Pick<Usage, 'gate_held' | 'pace_line'> & Partial<Pick<Usage, 'gate_start' | 'gate_under' | 'gate_pause_start' | 'gate_corner' | 'gate_free_day' | 'gate_free_hour'>>
type Pace = { from: number; to: number; now: number }

// How far the line a build must fit under is dropped from the pause line, in points: 0 until a wait holds
const dropOf = (u: Resume & Pick<Usage, 'gate_held'>) => u.gate_points - lineOf(u)

// A moment's x in % of the week's time, and the pace line's start
const xOf = (l: Pace, ms: number) => ((ms - (l.to - WEEK_MS)) / WEEK_MS) * 100
const fromOf = (l: Pace) => xOf(l, l.from)

// The pause line where the calendar is at `cal` %, the line a build must fit under (the resume line's while a wait holds)
export const pausePoint = (u: Resume & Pick<Usage, 'gate_held'> & Partial<Read>, cal: number) => pauseCal(shapeOf(u), cal, dropOf(u))

// The pause line where the calendar is at `cal` %, the mark the card says ("pause 55 %"), to a tenth
export const pauseMark = (u: Partial<Read> & Pick<Usage, 'gate_points'>, cal: number) => Math.round(pauseCal(shapeOf(u), cal) * 10) / 10

// The resume line there: the pause line less the gap, where builds go on after a wait
export const resumePoint = (u: Resume & Partial<Read>, cal: number) => pauseCal(shapeOf(u), cal, u.gate_points - resumeOf(u))

// Whether the week is over that line now, by the points it is ahead (behind: under 0), to the hundredth: far from the
// week's start the curve is a hair under the calendar plus the points, which is not an excess
export function overPause(u: Resume & Pick<Usage, 'gate_held' | 'calendar' | 'pace'> & Partial<Read>): boolean {
  const cal = u.calendar ?? 0
  return aheadOf(u) - behindOf(u) - (pausePoint(u, cal) - cal) > 0.005
}

// Where builds pause <minutes> after the read, in % of the week: the pause curve then (the resume line's while a wait
// holds); null from the week's last 12 h on (no pause then). With no pace line read, the calendar now, as it stays
export function pauseAt(u: Read & Pick<Usage, 'calendar'>, minutes: number): number | null {
  const l = paceMs(u)
  if (!l) return u.calendar != null ? pausePoint(u, u.calendar) : null
  const at = l.now + minutes * 60000
  return at < l.to - FREE_MS ? pauseY(shapeOf(u), fromOf(l), xOf(l, at), dropOf(u)) : null
}

// When the resume line (the pause curve less the gap: a wait ends there) climbs to `used`, in ms, not rounded; null when it
// does not before the reset
function climbs(u: Read, l: Pace, used: number): number | null {
  const [sh, from, drop] = [shapeOf(u), fromOf(l), u.gate_points - resumeOf(u)]
  const x = firstX((t) => pauseY(sh, from, t, drop) >= used, from, 100)
  return x == null ? null : l.to - WEEK_MS + (x / 100) * WEEK_MS
}

// When builds go on for one that starts <start> minutes after the read with <used> % of the week used: when the resume
// line climbs to it, to the nearest 10 minutes, not before that start; null from the week's last 12 h on (no pause then)
// or with no pace line read
export function goOn(u: Read, used: number, start = 0): Date | null {
  const l = paceMs(u)
  const at = l && climbs(u, l, used)
  if (!l || at == null) return null
  const step = Math.max(Math.round(at / STEP_MS), Math.ceil((l.now + start * 60000) / STEP_MS)) * STEP_MS
  return step < l.to - FREE_MS ? new Date(step) : null
}

// When the resume line climbs to <used> % of the week, in ms, not rounded, as usage.py's gate says a build's room
// comes ("waits for room · about 19:44"); null from the week's last 12 h on (no pause then) or with no pace line read
export function roomAt(u: Read, used: number): number | null {
  const l = paceMs(u)
  const at = l && climbs(u, l, used)
  return l && at != null && at < l.to - FREE_MS ? at : null
}
