// The usage gate: what it does this week, and the board's writes of it. Pure, no $: input.ts writes, register.tsx reads.
// gate.json holds { points } (on) or { points, on: false } (off); usage.py reads it before every build. A build waits
// while the week used is over the pace line (the calendar, or from a refill) plus `points`, never in the week's last
// 12 h (the maintainer, 2026-10-07: "a pacing mechanism, so that we could stretch the use of claude for the whole week");
// with the builds running and its own cost counted (gateroom.ts: room for it). After a wait, builds go on only under the
// resume line, `gap` points lower (the maintainer, 2026-10-14: "the unpause line which will be below the pause line and
// configurable", then "5"): usage.py writes state/gate-held.json while a wait holds. In budget mode (gate.json
// { points, budget }: the builds' own budget, usage/budget.py; the maintainer, 2026-10-14: "will builds still happen the
// whole week alongside with my own use?", then "A") the builds alone wait, while their own use is over their line:
// 0 where the pace line starts, the budget at the reset (budget.ts the rest). Before all of it, whatever else is set,
// gate.json's { keep }: the share of the week kept for your own work (the maintainer, 2026-10-15: "keep an eye on the
// usage, I want at least 20% left for my own use"); a build waits while the week is over 100 % less it.
import type { Timer } from 'claude-code'
import type { BoardData, GatePause, Usage } from './model.ts'
import { iso } from './reader/clock.ts'
import { GAP } from './reader/usage.ts'

export { GAP }

// budget: the builds' own budget, null in the pause line's mode; keep: the share kept for your own work, null when
// gate.json has none, and its switch
export type GateValue = { points: number; on: boolean; gap: number; resume: boolean; budget: number | null; keep: number | null
  keepOn: boolean }
type Resume = Pick<Usage, 'gate_points' | 'gate_gap' | 'gate_resume'>
type Builds = Pick<Usage, 'gate_budget' | 'gate_builds' | 'series' | 'calendar' | 'pace_line'>
type Week = Pick<Usage, 'pace' | 'calendar' | 'gate_on' | 'gate_points' | 'gate_free' | 'gate_gap' | 'gate_resume' | 'gate_held'> & Partial<Builds>

export const FREE_MS = 12 * 3600 * 1000                // no pause in the week's last 12 h (usage.py's FREE_HOURS)
export const BUDGET = 40                               // the builds' budget a switch to it starts from (the maintainer: "A", 40 %)
export const KEPT = 20                                 // the keep box's share before gate.json has one (the maintainer: "at least 20%")
export const STEP_MS = 10 * 60 * 1000                  // a time it says, to the nearest 10 minutes (dayview.ts too)

// The week used as the gate reads it: with its tenths when usage.py said them, else the whole % shown
export const usedOf = (u: Pick<Usage, 'week' | 'week_used'>) => u.week_used ?? u.week
// How far ahead of the calendar the week runs, in points (0 on pace or behind)
export const aheadOf = (u: Pick<Usage, 'pace'>) => (/ahead/.test(u.pace || '') ? parseInt(u.pace, 10) : 0)
// How far behind it, in points (0 on pace or ahead)
export const behindOf = (u: Pick<Usage, 'pace'>) => (/behind/.test(u.pace || '') ? parseInt(u.pace, 10) : 0)

// The resume line's gap (GAP when not said), its switch (on unless gate.json says false; the maintainer, 2026-10-14:
// "I'd rather make it a toggle instead of setting it to 0") and its points above the calendar as set, never under it
export const gapOf = (u: Pick<Usage, 'gate_gap'>) => Math.max(0, u.gate_gap ?? GAP)
export const resumeOn = (u: Pick<Usage, 'gate_resume'>) => u.gate_resume !== false
export const resumeSet = (u: Resume) => Math.max(0, u.gate_points - gapOf(u))
// Where builds go on after a wait, in points: the resume line, or the pause line with its switch off
export const resumeOf = (u: Resume) => (resumeOn(u) ? resumeSet(u) : u.gate_points)
// The line a build must fit under now, in points: the resume line while a wait holds, else the pause line
export const lineOf = (u: Resume & Pick<Usage, 'gate_held'>) => (u.gate_held ? resumeOf(u) : u.gate_points)

// The share of the week kept for your own work, %; null with none or its switch off
export const keepOf = (u: Pick<Usage, 'gate_keep' | 'gate_keep_on'>) => (u.gate_keep != null && u.gate_keep_on !== false ? u.gate_keep : null)
// Where builds stop for it, % of the week used (the charts' red line); null with no keep
export const keepLine = (u: Pick<Usage, 'gate_keep' | 'gate_keep_on'>) => (keepOf(u) != null ? 100 - keepOf(u)! : null)

// The builds' own budget, % of the week; null in the pause line's mode
export const budgetOf = (u: Pick<Usage, 'gate_budget'>) => (u.gate_budget != null ? u.gate_budget : null)
// The builds' own use so far, % of the week: the hours' last builds point, else usage.py's words; 0 when neither said it
export const buildsOf = (u: Pick<Usage, 'gate_builds' | 'series'>) => u.series?.builds?.at(-1)?.[1] ?? u.gate_builds ?? 0
// Where the builds' budget line is now, % of the week ("by now they may use 13 %"); null outside budget mode or with no
// calendar read
export function allowedOf(u: Partial<Builds>) {
  const [budget, calendar] = [u.gate_budget ?? null, calendarOf({ calendar: u.calendar ?? null, pace_line: u.pace_line })]
  return budget == null || calendar == null ? null : (budget * calendar) / 100
}

// What the gate does now: on (true unless gate.json says false), where builds pause (the calendar plus the points),
// whether that mark means anything (on, not the week's last 12 h, within the week) and whether builds wait now. In
// budget mode no pause mark: builds wait while a wait holds (usage.py) or their own use is over their line now
export function gateOf(u: Week) {
  const on = u.gate_on !== false
  if (u.gate_budget != null) {
    const allowed = allowedOf(u)
    const over = !!u.gate_held || (allowed != null && buildsOf(u) > allowed)
    return { on, pause: null, pauses: false, waits: on && !u.gate_free && over }
  }
  const pause = u.calendar != null ? u.calendar + u.gate_points : null
  const pauses = on && !u.gate_free && pause != null && pause <= 100
  return { on, pause, pauses, waits: pauses && aheadOf(u) > lineOf(u) }
}

// The pace line's start, end and read time, in ms; null when not read
export const paceMs = (u: Pick<Usage, 'pace_line'>) => line(u)
function line(u: Pick<Usage, 'pace_line'>) {
  const [from, to, now] = [u.pace_line?.from, u.pace_line?.to, u.pace_line?.now].map((t) => iso(t)?.getTime())
  return from != null && to != null && now != null && to > from ? { from, to, now } : null
}

// The calendar now, in % of the week: exact from the pace line when it was read, else usage.py's whole %
export function calendarOf(u: Pick<Usage, 'calendar' | 'pace_line'>): number | null {
  const l = line(u)
  return l ? (l.now - l.from) / (l.to - l.from) * 100 : u.calendar
}

// Where builds pause <minutes> after the read, in % of the week: the pace line then plus the points (the resume
// line's while a wait holds); null from the week's last 12 h on (no pause then). With no pace line read, the calendar
// now plus the points, as it stays
export function pauseAt(u: Resume & Pick<Usage, 'calendar' | 'gate_held' | 'pace_line'>, minutes: number): number | null {
  const l = line(u)
  if (!l) return u.calendar != null ? u.calendar + lineOf(u) : null
  const at = l.now + minutes * 60000
  return at < l.to - FREE_MS ? (at - l.from) / (l.to - l.from) * 100 + lineOf(u) : null
}

// When builds go on for one that starts <start> minutes after the read with <used> % of the week used: when the resume
// line (the pace line plus the points less the gap: a wait ends there) climbs to it, to the nearest 10 minutes, not before that start; null from the
// week's last 12 h on (no pause then) or with no pace line read
export function goOn(u: Resume & Pick<Usage, 'pace_line'>, used: number, start = 0): Date | null {
  const l = line(u)
  if (!l) return null
  const at = climbs(l, resumeOf(u), used)
  const step = Math.max(Math.round(at / STEP_MS), Math.ceil((l.now + start * 60000) / STEP_MS)) * STEP_MS
  return step < l.to - FREE_MS ? new Date(step) : null
}

// When the resume line climbs to <used> % of the week, in ms, not rounded, as usage.py's gate says a build's room
// comes ("waits for room · about 19:44"); null from the week's last 12 h on (no pause then) or with no pace line read
export function roomAt(u: Resume & Pick<Usage, 'pace_line'>, used: number): number | null {
  const l = line(u)
  if (!l) return null
  const at = climbs(l, resumeOf(u), used)
  return at < l.to - FREE_MS ? at : null
}

// When the pace line plus `points` reaches `used` %, in ms
const climbs = (l: { from: number; to: number }, points: number, used: number) => l.from + (l.to - l.from) * (used - points) / 100

// When builds go on again, as usage.py says it while they wait ("on pace again about Thu 14:20"): "builds go on about
// Thu 14:20" (the maintainer, 2026-10-14); '' when it says none
export const goOnSaid = (u: Pick<Usage, 'gate_back'>) => (u.gate_back ? 'builds go on about ' + u.gate_back : '')

// The gate's words, in parts from the most to the least needed: "2 % ahead", "builds go on about Thu 14:20" (`back`:
// usage.py's time, or the board's own from the week's hours, with how long), "no pause from Sun 20:00"; under the
// line "on pace" (or "2 % ahead (3 % allowed)"); [] when it is off
export function gateParts(u: Week & Pick<Usage, 'gate_back' | 'gate_opens'>, back = goOnSaid(u)): string[] {
  const g = gateOf(u)
  const ahead = aheadOf(u)
  if (!g.on) return []
  if (u.gate_free) return ["no pause in the week's last 12 h"]
  const opens = u.gate_opens ? ['no pause from ' + u.gate_opens] : []
  if (u.gate_budget != null) return ['builds ' + Math.round(buildsOf(u)) + ' % of their ' + u.gate_budget + ' %', ...(g.waits && back ? [back] : []), ...opens]
  if (g.waits) return [ahead + ' % ahead', ...(back ? [back] : []), ...opens]
  return [ahead > 0 ? ahead + ' % ahead (' + u.gate_points + ' % allowed)' : 'on pace', ...opens]
}

// A runner's wait at the gate in words (the maintainer, 2026-10-13: room for the next build): "waits for room · about
// 02:10", the time usage.py said its room comes (today's without its day); `roomAbout` the time's part alone
export const roomAbout = (p: GatePause) => (p.until ? ' · about ' + p.until : '')
export const roomWait = (p: GatePause) => 'waits for room' + roomAbout(p)

// The gate as its box set it, and its writes: GATE_MS after the last of a run of presses, one at a time, the latest
// last. `seq` counts the presses, `written` the last one on disk
export const GATE_MS = 300
export const gate = {
  want: null as GateValue | null,
  seq: 0,
  written: 0,
  writing: null as Promise<void> | null,
  timer: null as Timer | null,
  settling: false,                                     // a run of presses goes on: GATE_MS has not passed since its last
}

// The box's value is on disk and no write runs
export const gateSettled = () => gate.want != null && gate.written === gate.seq && !gate.writing
// A run of presses on the gate's box still going on: the charts keep their pictures till GATE_MS after its last press
// (chart.ts keeper), not till gate.json is written, which a busy Mac makes slow (the maintainer, 2026-10-15: "it takes
// a couple of seconds to update the chart when changing budget value")
export const pressing = () => gate.settling

// The board's data with the box's gate in it
export const withGate = (d: BoardData | null, g: GateValue): BoardData | null =>
  (d && d.usage ? { ...d, usage: { ...d.usage, gate_points: g.points, gate_on: g.on, gate_gap: g.gap, gate_resume: g.resume,
    gate_budget: g.budget ?? undefined, gate_keep: g.keep ?? undefined, gate_keep_on: g.keepOn } } : d)

// A read of progress.py that began before the box's last write landed says the old gate: the box's value stays the
// truth. Once a read began and ended with the box's value on disk, the read is the truth again
export function afterRead(d: BoardData, settledAtStart: boolean): BoardData {
  if (gate.want != null && !(settledAtStart && gateSettled())) return withGate(d, gate.want) || d
  gate.want = null
  return d
}

// gate.json: the gap only when it is not the default, "resume" and "on" only when off, the budget only in its mode, the
// keep once set, "keep_on" only when off
export const gateJson = (want: GateValue) => JSON.stringify({ points: want.points, ...(want.gap !== GAP ? { gap: want.gap } : {}),
  ...(want.resume ? {} : { resume: false }), ...(want.on ? {} : { on: false }), ...(want.budget != null ? { budget: want.budget } : {}),
  ...(want.keep != null ? { keep: want.keep, ...(want.keepOn ? {} : { keep_on: false }) } : {}) })

// The gate as it is now, from the board's read (the box's value, while pressed, is in it: withGate)
export const gateNow = (u: Usage | null | undefined): GateValue => ({ points: u?.gate_points ?? 0, on: u?.gate_on !== false,
  gap: gapOf(u || {}), resume: u?.gate_resume !== false, budget: u ? budgetOf(u) : null, keep: u?.gate_keep ?? null,
  keepOn: u?.gate_keep_on !== false })
