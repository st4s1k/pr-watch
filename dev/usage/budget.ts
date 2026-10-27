// The builds' lines and the gate's modes (the maintainer, 2026-10-14: "will builds still happen the whole week alongside with
// my own use?", then "A" to mockups/usage-builds-budget, with a 40 % budget; 2026-10-15: "maybe a dropdown with usage
// modes ... put them together somehow beautifully", then "yes" to mockups/usage-onemode; 2026-10-19: "controlling the rate
// of change for the usage build line would be nice", then "yes, speed limit, fold it in"). Before the budget the gate
// capped only the week's total, so the runners spent about 30 % of the week in their first 16 h and then stopped.
//
// gate.json's "mode" is one of whole (builds never wait), workdays (keep "keep_day" % of the week for each work day left),
// share (keep "keep" %), calendar (the pause line: usage.ts), budget, rate and auto (the maintainer's average work day,
// learned over 4 weeks by workday.ts, in place of "keep_day"; the builds' rate is what is left over the time to the reset).
// Every number stays when the mode changes:
// points, gap, resume, keep, keep_day, budget (40 by default) and rate (5 by default). A gate.json with no valid "mode"
// (one the board wrote before it) maps once: "budget" a number: budget; "on" not false: calendar; "keep" a number and
// "keep_on" not false: share; else whole. The file is not rewritten: the board's first write adds "mode". The mapping,
// the numbers' defaults, the work days and the day's start are the board's own (devboard/hooks/reader/gatemode.ts).
//
// The builds' own line is one line from a start point at a slope (lineFrom). Budget: 0 where the pace line starts (the
// week's start, or a refill) to the budget at the reset. Rate: each day it starts at the builds' own use at the day's start
// (the reset's hour) and climbs at the rate a day; a quiet day is not carried over. Auto: curve.ts's curve, free from Fri
// 17:00. Auto (daily): the same as the rate, its rate what is left of
// the week at the day's start, less the learned day × the work days left, spread evenly to the reset. A build waits while
// the builds' own use (builds.ts: the runners' sessions) plus what the builds running still spend and its own cost is over
// the line now, or while the week's total plus those would pass 100 % (auto-daily: 100 % less what is kept); never in the
// week's last 12 h (auto and auto-daily wait then too). The maintainer's own sessions and PR Watch's are never held. Pure:
// usage.ts reads the files and says the words. Moments in microseconds (py.ts).
import { DEFAULTS as BOARD, dayStart as boardDayStart, modeOf, numberOf, workdaysLeft as boardWorkdays } from '../devboard/hooks/reader/gatemode.ts'
import { buildsAt, type Curve, first, freeFrom, isCurve, pauseAt as curvePause } from './curve.ts'
import { HOUR, pyMax, pyMin, secondsUs, seconds } from './py.ts'

export { modeOf }
export const MODES = ['whole', 'workdays', 'share', 'calendar', 'budget', 'rate', 'auto', 'auto-daily'] as const
export const DEFAULTS: Record<string, number> = { keep_day: BOARD.keepDay, keep: BOARD.keep, budget: BOARD.budget,   // each choice's number
  rate: BOARD.rate, start: BOARD.start, under: BOARD.under, pause_start: BOARD.pauseStart,   // before gate.json has one
  corner: BOARD.corner, free_day: BOARD.freeDay, free_hour: BOARD.freeHour }
const TOPS: Record<string, number> = { corner: 1, free_day: 7, free_hour: 23 }   // the most each curve number may be (100 if not here)
export const DAY = 86400                             // seconds

// A line: its start (at0) and use there (y0, % of the week), its slope (perSec, % a second), where it ends (null: at the
// reset), and the zone its start was written in (null: this Mac's; a piece kept from now: UTC, as usage.py had it)
export type Line = { at0: number; y0: number; perSec: number; end: number | null; zone?: number | null }
export type Rule = Record<string, unknown>
export type Walk = [number, number][]                // a course: [moment, % used] each

// gate.json's `key`, 0 to its top (1 to 7 for the free day); its default when it has none or it is not a number
export const number = (rule: Rule, key: string) => numberOf(rule, key, DEFAULTS[key]!, TOPS[key] ?? 100, key === 'free_day' ? 1 : 0)

// The latest moment up to `now` at the reset's hour and minute, this Mac's time: where a rate's day starts
export const dayStart = (now: number, reset: number) =>
  boardDayStart(new Date(Math.floor(now / 1000)), new Date(Math.floor(reset / 1000))).getTime() * 1000

// The work days (Mon-Fri) from today on whose date is before the reset's date, this Mac's time: Thu with a Monday reset
// gives Thu and Fri; the reset's own Monday never counts
// (today until its end hour `end`: the usual end of day, hours)
export const workdaysLeft = (now: number, reset: number, end = BOARD.dayEnd) =>
  boardWorkdays(new Date(Math.floor(now / 1000)), new Date(Math.floor(reset / 1000)), end)

// The share of the week kept for the maintainer's own work, %: workdays "keep_day" (8) a work day left, at most 100;
// auto-daily the learned work day `day` (workday.ts; "keep_day" before there is one) the same way; share "keep" (20);
// auto's curve keeps none: it is the line that holds the builds back
export function kept(rule: Rule, now: number, reset: number, day: number | null = null, end = BOARD.dayEnd): number {
  const mode = modeOf(rule)
  if (mode === 'auto') return 0.0
  if (mode === 'auto-daily') return pyMin(100.0, (day ?? DEFAULTS.keep_day!) * workdaysLeft(now, reset, end))
  if (mode === 'workdays') return pyMin(100.0, number(rule, 'keep_day') * workdaysLeft(now, reset, end))
  return number(rule, 'keep')
}

// A line from the start point (`at0`, `y0`) at a slope, at `at`, in % of the week
export const lineFrom = (at0: number, y0: number, perSec: number, at: number) => y0 + perSec * seconds(at - at0)

// The budget's line: 0 at `start`, `budget` at `reset`
export const budgetLine = (budget: number, start: number, reset: number): Line =>
  ({ at0: start, y0: 0.0, perSec: budget / seconds(reset - start), end: null, zone: 0 })

// The builds' own use at `at`, from their course (`walk`): its last point up to then, 0 before
export function ownAt(walk: Walk, at: number): number {
  let y = 0.0
  for (const [moment, used] of walk) {
    if (moment > at) break
    y = used
  }
  return y
}

// The next day's start after the day that starts at `day`: 23 to 25 h on
const nextDay = (day: number, reset: number) => dayStart(day + 36 * HOUR, reset)

// The rate's line for the day that holds `at`: from the builds' own use at the day's start, `rate` % a day, ending
// where the next day starts
export function rateLine(rate: number, walk: Walk, at: number, reset: number): Line {
  const day = dayStart(at, reset)
  return { at0: day, y0: ownAt(walk, day), perSec: rate / DAY, end: nextDay(day, reset), zone: null }
}

// Auto's line for the day that holds `at`: from the builds' own use at the day's start (`walk`), up by what the week has
// left then (`weekWalk`: the week's course) less the share kept for the maintainer (`day` × the work days left), spread
// evenly over the time to the reset; the day's end as the rate's
export function autoLine(day: number | null, walk: Walk, weekWalk: Walk, at: number, reset: number, end = BOARD.dayEnd): Line {
  const day0 = dayStart(at, reset)
  const room = pyMax(0.0, 100 - ownAt(weekWalk, day0) - kept({ mode: 'auto-daily' }, day0, reset, day, end))
  const left = seconds(reset - day0)                 // not over after the reset (a reading kept a few minutes past it)
  return { at0: day0, y0: ownAt(walk, day0), perSec: left > 0 ? room / left : 0.0, end: nextDay(day0, reset), zone: null }
}

// A function from a moment to the builds' line there: the budget's one line, auto's curve, or the rate's or
// auto-daily's line of that moment's day (auto-daily: `weekWalk` the week's course, `day` the learned work day, `end` the
// usual end of day)
export function lineMaker(mode: string, rule: Rule, walk: Walk, start: number, reset: number, weekWalk: Walk | null = null,
  day: number | null = null, end = BOARD.dayEnd): (at: number) => Line | Curve {
  if (mode === 'rate') {
    const rate = number(rule, 'rate')
    return (at) => rateLine(rate, walk, at, reset)
  }
  if (mode === 'auto') {
    const free = freeFrom(Math.trunc(number(rule, 'free_day')), Math.trunc(number(rule, 'free_hour')), reset)
    const fixed: Curve = { at0: start, reset, perSec: number(rule, 'start') / DAY, under: number(rule, 'under'),
      corner: number(rule, 'corner'), free, end: null }
    return () => fixed
  }
  if (mode === 'auto-daily') return (at) => autoLine(day, walk, weekWalk ?? [], at, reset, end)
  const fixed = budgetLine(number(rule, 'budget'), start, reset)
  return () => fixed
}

// The pause line where the calendar is at `cal` %, less `drop` (the resume line's): curve.ts's, from 0
export const pauseAt = (cal: number, points: number, drop: number, rule: Rule) =>
  curvePause(cal, points, drop, number(rule, 'pause_start'), number(rule, 'corner'))

// A Line or the curve at `at`, in % of the week
export const lineAt = (line: Line | Curve, at: number) =>
  isCurve(line) ? buildsAt(line, at) : lineFrom(line.at0, line.y0, line.perSec, at)

// When the line reaches `used` %: null when it never does (a slope of 0, or past the line's end); a use under its
// start gives its start. The curve: its first moment there, up to where the builds are free
export function reaches(line: Line | Curve, used: number): number | null {
  if (isCurve(line)) {
    const free = line.free !== null && line.free > line.at0 ? line.free : line.reset
    return first((at) => buildsAt(line, at) >= used, line.at0, free)
  }
  if (line.perSec <= 0) return null
  const at = line.at0 + secondsUs(pyMax(0.0, used - line.y0) / line.perSec)
  return line.end !== null && at > line.end ? null : at
}

// What the gate does now with the builds' own line: {line: the line now, over: the builds over it, full: the week
// would pass `top`, waits, free: the week's last 12 h, back: when the line reaches own + need (null when the week would be
// full, or not before `opens`; a rate's, when the next day's line has climbed `need` from the builds' use), opens}
export type BudgetGate = { line: number; over: boolean; full: boolean; waits: boolean; free: boolean; back: number | null; opens: number }

// `own`: the builds' own use, `used`: the week's total, `need`: what the builds running still spend and this one's
// cost, all in % of the week; `top`: where the week may go (100, auto: less what is kept)
export function gate(own: number, used: number, line: Line | Curve, now: number, opens: number, need = 0.0, top = 100): BudgetGate {
  const nowLine = lineAt(line, now)
  const free = now >= opens
  const [over, full] = [own + need > nowLine, used + need > top]
  let back: number | null = null
  if (over && !full) {
    back = reaches(line, own + need)
    if (back === null && !isCurve(line) && line.end !== null && line.perSec > 0) {   // a rate's day ends: the next line starts
      back = line.end + secondsUs(need / line.perSec)                                  // at their use, so the cost climbs first
    }
  }
  return { line: nowLine, over, full, waits: (over || full) && !free, free, back: back !== null && back < opens ? back : null, opens }
}

// When the builds' wait now began, walking their course (`walk`, usage.ts's course()) as the pause line's waited() walks
// the week's: a wait runs while they are over their line there (`lineFor`: a moment's line), none in the week's last 12 h;
// null when they are under it now
export function waited(walk: Walk, lineFor: (at: number) => Line | Curve, opens: number): number | null {
  let since: number | null = null
  for (const [at, y] of walk) {
    if (at < opens && y > lineAt(lineFor(at), at)) since = since ?? at
    else since = null
  }
  return since
}
