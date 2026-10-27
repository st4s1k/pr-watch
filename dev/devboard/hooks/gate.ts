// The usage gate: what it does this week, and the board's writes of it. Pure, no $: input.ts writes, register.tsx reads.
// gate.json holds { mode, points, gap?, resume?, budget, keep, keep_day, rate }: what builds may use (reader/gatemode.ts;
// the maintainer, 2026-10-15: "maybe a dropdown with usage modes ... put them together somehow beautifully"), each
// choice keeping its own numbers. whole: builds never wait. workdays and share: a build waits while the week is over
// 100 % less the share kept for your own work (the maintainer, 2026-10-15: "keep an eye on the usage, I want at least 20%
// left for my own use"): `keep_day` % for each work day left, or `keep` %. calendar: a build waits while the week
// used is over the pace line (the calendar, or from a refill) plus `points`, never in the week's last 12 h (the
// maintainer, 2026-10-07: "a pacing mechanism, so that we could stretch the use of claude for the whole week"); with the
// builds running and its own cost counted (gateroom.ts: room for it); after a wait, builds go on only under the resume
// line, `gap` points lower (the maintainer, 2026-10-14: "the unpause line which will be below the pause line and
// configurable", then "5"): usage.ts writes state/gate-held.json while a wait holds. budget and rate: the builds alone
// wait, while their own use is over their line (usage/budget.ts; ownLine below, budget.ts the rest): the budget's runs
// from 0 where the pace line starts to the budget at the reset (the maintainer, 2026-10-14: "will builds still happen the
// whole week alongside with my own use?", then "A"), the rate's starts each day at their use at the day's start and
// climbs `rate` % (2026-10-19: "controlling the rate of change for the usage build line would be nice"); auto (daily): the
// rate's day line with the rate what is left after your learned work day × the work days left, evenly to the reset, and no
// last-12-h exemption (2026-10-15: "yes"), a piece of line for each recalculation (the board draws them all); auto: the
// builds' curve (curve.ts: from 0 at `start` % a day, turning into the calendar less `under` %, free from Fri 17:00), and
// the pause line is that kind of curve too, from 0 (the maintainer, 2026-10-20).
import type { Timer } from 'claude-code'
import type { BoardData, GateMode, GatePause, Usage } from './model.ts'
import { iso } from './reader/clock.ts'
import { MAX, TOP } from './gatelimits.ts'
import { buildsY, freeX, shapeOf, WEEK_MS } from './curve.ts'
import { DEFAULTS, dayLine, dayStart, fieldsOf, keptOf, MODES } from './reader/gatemode.ts'
import { GAP } from './reader/usage.ts'
import { overPause, pauseMark } from './gatepause.ts'

export { GAP, WEEK_MS }
export { goOn, pauseAt, roomAt } from './gatepause.ts'

// What builds may use and every number of every choice (they stay when the choice changes): the pause points and the
// gap, the builds' budget and rate, the kept share (share) and per work day (workdays), and the curves': the builds'
// start, their line under the calendar, the pause line's start, the corner, and the day and hour they are free from
export type GateValue = { mode: GateMode; points: number; gap: number; budget: number; keep: number; keepDay: number
  rate: number; start: number; under: number; pauseStart: number; corner: number; freeDay: number; freeHour: number }
export type Resume = Pick<Usage, 'gate_points' | 'gate_gap' | 'gate_resume'>
type Own = Pick<Usage, 'calendar' | 'series' | 'pace_line'> & Partial<Pick<Usage, 'gate_mode' | 'gate_budget' | 'gate_rate' | 'gate_rate_from' | 'gate_allowed' | 'gate_builds' | 'gate_on' | 'gate_keep' | 'gate_auto_rate' | 'gate_start' | 'gate_under' | 'gate_pause_start' | 'gate_corner' | 'gate_free_day' | 'gate_free_hour' | 'gate_points' | 'gate_pieces'>>
type Week = Pick<Usage, 'pace' | 'calendar' | 'gate_on' | 'gate_points' | 'gate_free' | 'gate_gap' | 'gate_resume' | 'gate_held'> & Partial<Own> & Partial<Pick<Usage, 'week' | 'week_used'>>

export const FREE_MS = 12 * 3600 * 1000                // no pause in the week's last 12 h (usage.ts's FREE_HOURS)

// The number each choice's box sets: its field of the gate's value and its top (the work days' share a day up to 20: five
// days of it fill the week; the pause points up to the box's MAX); whole has no box
export type Field = 'keepDay' | 'keep' | 'points' | 'budget' | 'rate' | 'start' | 'under' | 'pauseStart' | 'corner' | 'freeDay' | 'freeHour'
export const FIELD: Record<GateMode, { field: Field; max: number; step?: number } | null> = { whole: null, workdays: { field: 'keepDay', max: 20 },
  share: { field: 'keep', max: TOP, step: 0.5 }, calendar: { field: 'points', max: MAX }, budget: { field: 'budget', max: TOP }, rate: { field: 'rate', max: TOP },
  auto: null, 'auto-daily': null }
export const isMode = (v: string): v is GateMode => (MODES as string[]).includes(v)
export const STEP_MS = 10 * 60 * 1000                  // a time it says, to the nearest 10 minutes (dayview.ts too)

// The week used as the gate reads it: with its tenths when usage.ts said them, else the whole % shown
export const usedOf = (u: Pick<Usage, 'week' | 'week_used'>) => u.week_used ?? u.week
// A % with one decimal (the maintainer, 2026-10-20: "show tenths everywhere"): the week, the calendar and the gap add up
export const tenth = (n: number) => n.toFixed(1)
// How far ahead of the calendar the week runs, in points (0 on pace or behind)
export const aheadOf = (u: Pick<Usage, 'pace'>) => (/ahead/.test(u.pace || '') ? Number.parseFloat(u.pace) : 0)
// How far under it, in points (0 on pace or ahead); the pace says "to spare", old state files "behind"
export const behindOf = (u: Pick<Usage, 'pace'>) => (/behind|to spare/.test(u.pace || '') ? Number.parseFloat(u.pace) : 0)

// The resume line's gap (GAP when not said), its switch (on unless gate.json says false; the maintainer, 2026-10-14:
// "I'd rather make it a toggle instead of setting it to 0") and its points above the calendar as set, never under it
export const gapOf = (u: Pick<Usage, 'gate_gap'>) => Math.max(0, u.gate_gap ?? GAP)
export const resumeOn = (u: Pick<Usage, 'gate_resume'>) => u.gate_resume !== false
export const resumeSet = (u: Resume) => Math.max(0, u.gate_points - gapOf(u))
// Where builds go on after a wait, in points: the resume line, or the pause line with its switch off
export const resumeOf = (u: Resume) => (resumeOn(u) ? resumeSet(u) : u.gate_points)
// The line a build must fit under now, in points: the resume line while a wait holds, else the pause line
export const lineOf = (u: Resume & Pick<Usage, 'gate_held'>) => (u.gate_held ? resumeOf(u) : u.gate_points)

// What builds may use now: gate.json's mode as usage.ts's read says it; before it says one (an older read), what the
// fields say
export function modeNow(u: Pick<Usage, 'gate_mode' | 'gate_budget' | 'gate_keep' | 'gate_on'>): GateMode {
  return u.gate_mode ?? (u.gate_budget != null ? 'budget' : u.gate_on === false ? (u.gate_keep != null ? 'share' : 'whole') : 'calendar')
}

// Whether the builds have a line of their own: the budget's, the rate's, auto's or auto (daily)'s
export const ownMode = (u: Parameters<typeof modeNow>[0]) => ['budget', 'rate', 'auto', 'auto-daily'].includes(modeNow(u))

// The share of the week kept for your own work, %; null with none (workdays and share keep one)
export const keepOf = (u: Pick<Usage, 'gate_keep'>) => u.gate_keep ?? null
// Where builds stop for it, % of the week used (the charts' red line); null with no keep
export const keepLine = (u: Pick<Usage, 'gate_keep'>) => (keepOf(u) != null ? 100 - keepOf(u)! : null)

// The builds' own use so far, % of the week: the hours' last builds point, else usage.ts's words; 0 when neither said it
export const buildsOf = (u: Pick<Usage, 'gate_builds' | 'series'>) => u.series?.builds?.at(-1)?.[1] ?? u.gate_builds ?? 0

// The builds' own line, from a start point at a slope, x in % of the week's time, y in % of the week used (the budget's
// and the rate's are one line; budget.ts's Line); `end` where it stops (a rate's day end), null at the reset. Auto's is
// a curve: `at` says its height, `free` where it goes to 100 % (null: never)
export type OwnLine = { x0: number; y0: number; slope: number; end: number | null; at?: (x: number) => number; free?: number | null }
export const lineAt = (l: OwnLine, x: number) => (l.at ? l.at(x) : l.y0 + l.slope * (x - l.x0))

// A moment's x, in % of the week's time (the week starts a week before the pace line ends); null with no pace line read
const weekX = (u: Pick<Usage, 'pace_line'>, ms: number) => {
  const l = line(u)
  return l ? ((ms - (l.to - WEEK_MS)) / WEEK_MS) * 100 : null
}

// A piece's start (an ISO time of the pieces file), x in % of the week's time; null with no pace line read
export function pieceX(u: Pick<Usage, 'pace_line'>, at: string) {
  const ms = iso(at)?.getTime()
  return ms != null ? weekX(u, ms) : null
}

// The builds' line: the budget's, from [where the pace line starts, 0] up to the budget at the reset; the rate's, from
// [where the day starts, their use then] up by the rate over a day (auto (daily): the last piece the gate kept, else the
// rate usage.ts says); auto's curve
// from the pace line's start; null in the other choices, and a day's line with no pace line read or no use at the day's start
export function ownLine(u: Own): OwnLine | null {
  const l = line(u)
  const mode = modeNow(u)
  const from = u.series?.from ?? (l ? weekX(u, l.from) : null) ?? 0
  if (mode === 'budget' && u.gate_budget != null) return { x0: from, y0: 0, slope: u.gate_budget / (100 - from), end: null }
  if (mode === 'auto') {
    const [sh, free] = [shapeOf(u), l ? freeX(shapeOf(u), l.to) : null]
    return { x0: from, y0: 0, slope: 0, end: null, free, at: (x) => buildsY(sh, from, x, free) }
  }
  const piece = mode === 'auto-daily' && l ? u.gate_pieces?.at(-1) : undefined       // the piece the gate is on: its own start and slope
  if (piece && pieceX(u, piece.at) != null) {
    const [start, reset] = [dayStart(new Date(iso(piece.at)!), new Date(l!.to)), new Date(l!.to)]
    return { x0: pieceX(u, piece.at)!, y0: piece.y0, slope: (piece.per_day * 7) / 100,
      end: weekX(u, dayStart(new Date(start.getTime() + 36 * 3600 * 1000), reset).getTime())! }
  }
  const perDay = mode === 'auto-daily' ? u.gate_auto_rate : (u.gate_rate ?? DEFAULTS.rate)
  if (!dayLine(mode) || !l || u.gate_rate_from == null || perDay == null) return null
  const start = dayStart(new Date(l.now), new Date(l.to))
  const x0 = weekX(u, start.getTime())!   // (their use at that start is usage.ts's, up to a minute old: a minute's slip once a day)
  const next = weekX(u, dayStart(new Date(start.getTime() + 36 * 3600 * 1000), new Date(l.to)).getTime())!   // the next day: 23 to 25 h on
  return { x0, y0: u.gate_rate_from, slope: (perDay * 7) / 100, end: next }
}

// The calendar now as the builds' line reads it, in % of the week's time: the read's moment, else usage.ts's whole %
const nowX = (u: Pick<Usage, 'pace_line' | 'calendar'>) => {
  const l = line(u)
  return l ? weekX(u, l.now) : u.calendar
}

// Where the builds' line is now, % of the week ("by now they may use 13 %"); null outside the modes with a line of their
// own or with no calendar read; a day line's (rate, auto (daily)) from usage.ts's words when no pace line was read
export function allowedOf(u: Own) {
  const [l, x] = [ownLine(u), nowX(u)]
  if (l && x != null) return lineAt(l, x)
  return dayLine(modeNow(u)) && u.gate_rate_from != null && u.gate_allowed != null ? u.gate_rate_from + u.gate_allowed : null
}

// The day line's day (rate, auto (daily)): what the builds used today and their line today, % of the week from the day's start
// (3 and 4 in "builds used 3 % today · their line now: 4 %"); null in the others or with no line read
export function todayOf(u: Own) {
  const allowed = allowedOf(u)
  return !dayLine(modeNow(u)) || allowed == null || u.gate_rate_from == null ? null
    : { own: Math.max(0, buildsOf(u) - u.gate_rate_from), allowed: allowed - u.gate_rate_from, from: u.gate_rate_from }
}

// What the gate says builds do under a choice that keeps a share, or none: "builds never wait" (the whole week), "builds
// stop at 84 %" (work days, a share); null in the others
export function stopWords(u: Pick<Usage, 'gate_mode' | 'gate_budget' | 'gate_keep' | 'gate_on'>) {
  const mode = modeNow(u)
  return mode === 'whole' ? 'builds never wait' : mode === 'workdays' || mode === 'share' ? 'builds stop at ' + keepLine(u) + ' %' : null
}

// What the gate does now: on (the pause line or the builds' own line holds: calendar, budget, rate, auto, auto (daily)),
// where builds pause (the pause curve, curve.ts), whether that mark means anything (on, not the week's last 12 h, within
// the week) and whether builds wait now. In budget and rate mode no pause mark: builds wait while a wait holds (usage.ts)
// or their own use is over their line now; auto and auto (daily) the same, auto (daily) or while the week is over the line
// the share kept sets, the last 12 h no exemption; in workdays and share while the week is over that line; never in whole
export function gateOf(u: Week) {
  const mode = modeNow(u)
  if (mode === 'budget' || mode === 'rate' || mode === 'auto' || mode === 'auto-daily') {
    const [allowed, stop] = [allowedOf(u), mode === 'auto-daily' ? keepLine(u) : null]
    const over = !!u.gate_held || (allowed != null && buildsOf(u) > allowed) || (stop != null && usedOf({ week: u.week ?? 0, week_used: u.week_used }) > stop)
    return { on: true, pause: null, pauses: false, waits: (mode === 'auto' || mode === 'auto-daily' || !u.gate_free) && over }
  }
  if (mode === 'workdays' || mode === 'share') {
    const line = keepLine(u)
    return { on: false, pause: null, pauses: false, waits: line != null && usedOf({ week: u.week ?? 0, week_used: u.week_used }) > line }
  }
  const on = mode === 'calendar'
  const pause = u.calendar != null ? pauseMark(u, u.calendar) : null
  const pauses = on && !u.gate_free && pause != null && pause <= 100
  return { on, pause, pauses, waits: pauses && overPause(u) }
}

// The pace line's start, end and read time, in ms; null when not read
export const paceMs = (u: Pick<Usage, 'pace_line'>) => line(u)
function line(u: Pick<Usage, 'pace_line'>) {
  const [from, to, now] = [u.pace_line?.from, u.pace_line?.to, u.pace_line?.now].map((t) => iso(t)?.getTime())
  return from != null && to != null && now != null && to > from ? { from, to, now } : null
}

// The calendar now, in % of the week: exact from the pace line when it was read, else usage.ts's whole %
export function calendarOf(u: Pick<Usage, 'calendar' | 'pace_line'>): number | null {
  const l = line(u)
  return l ? (l.now - l.from) / (l.to - l.from) * 100 : u.calendar
}

// When builds go on again, as usage.ts says it while they wait ("on pace again about Thu 14:20"): "builds go on about
// Thu 14:20" (the maintainer, 2026-10-14); '' when it says none
export const goOnSaid = (u: Pick<Usage, 'gate_back'>) => (u.gate_back ? 'builds go on about ' + u.gate_back : '')

// The gate's words, in parts from the most to the least needed: "2 % ahead", "builds go on about Thu 14:20" (`back`:
// usage.ts's time, or the board's own from the week's hours, with how long), "no pause from Sun 20:00"; under the
// line "on pace" (or "2 % ahead (3 % allowed)"); [] when it is off
export function gateParts(u: Week & Pick<Usage, 'gate_back' | 'gate_opens'>, back = goOnSaid(u)): string[] {
  const g = gateOf(u)
  const ahead = aheadOf(u)
  if (!g.on) return []
  if (u.gate_free) return ["no pause in the week's last 12 h"]
  const opens = u.gate_opens ? ['no pause from ' + u.gate_opens] : []
  const today = todayOf(u)
  if (today) return ['builds ' + Math.round(today.own) + ' % of their ' + Math.round(today.allowed) + ' % today', ...(g.waits && back ? [back] : []), ...opens]
  if (u.gate_budget != null) return ['builds ' + Math.round(buildsOf(u)) + ' % of their ' + u.gate_budget + ' %', ...(g.waits && back ? [back] : []), ...opens]
  if (g.waits) return [tenth(ahead) + ' % ahead', ...(back ? [back] : []), ...opens]
  return [ahead > 0 ? tenth(ahead) + ' % ahead (' + u.gate_points + ' % allowed)' : 'on pace', ...opens]
}

// A runner's wait at the gate in words (the maintainer, 2026-10-13: room for the next build): "waits for room · about
// 02:10", the time usage.ts said its room comes (today's without its day); `roomAbout` the time's part alone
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

// Your usual end of day, hours: the learned one, else 18:00
export const dayEndOf = (u: Pick<Usage, 'gate_day_end'>) => u.gate_day_end ?? DEFAULTS.dayEnd

// The share kept for your own work under the gate's choice, % of the week; null in the others. Work days count from the
// read to the pace line's end (none with no pace line read), today until your usual end of day; auto (daily)'s work day
// is the learned one
export function keptNow(g: GateValue, u: Pick<Usage, 'pace_line' | 'gate_auto_day' | 'gate_day_end'>) {
  const l = line(u)
  return keptOf(g.mode, g.keep, g.mode === 'auto-daily' ? u.gate_auto_day ?? DEFAULTS.keepDay : g.keepDay, l ? new Date(l.now) : null,
    l ? new Date(l.to) : null, dayEndOf(u))
}

// The board's data with the box's gate in it
export function withGate(d: BoardData | null, g: GateValue): BoardData | null {
  if (!d || !d.usage) return d
  const { gate_budget, gate_keep, ...rest } = d.usage
  return { ...d, usage: { ...rest, gate_mode: g.mode, gate_points: g.points, gate_gap: g.gap, gate_resume: true, gate_budget_set: g.budget,
    gate_keep_set: g.keep, gate_keep_day: g.keepDay, gate_rate: g.rate, gate_start: g.start, gate_under: g.under,
    gate_pause_start: g.pauseStart, gate_corner: g.corner, gate_free_day: g.freeDay, gate_free_hour: g.freeHour, ...fieldsOf(g.mode, g.budget, keptNow(g, d.usage)) } }
}

// A read of run-queue.sh progress that began before the box's last write landed says the old gate: the box's value stays the
// truth. Once a read began and ended with the box's value on disk, the read is the truth again
export function afterRead(d: BoardData, settledAtStart: boolean): BoardData {
  if (gate.want != null && !(settledAtStart && gateSettled())) return withGate(d, gate.want) || d
  gate.want = null
  return d
}

// gate.json: the mode and every number (each choice keeps its own), the gap only when it is not the default. No "resume":
// the box has no switch for it, so the first write of the board puts the resume line back on
export const gateJson = (want: GateValue) => JSON.stringify({ mode: want.mode, points: want.points, ...(want.gap !== GAP ? { gap: want.gap } : {}),
  budget: want.budget, keep: want.keep, keep_day: want.keepDay, rate: want.rate, start: want.start, under: want.under,
  pause_start: want.pauseStart, corner: want.corner, free_day: want.freeDay, free_hour: want.freeHour })

// The gate as it is now, from the board's read (the box's value, while pressed, is in it: withGate)
export const gateNow = (u: Usage | null | undefined): GateValue => ({ mode: u ? modeNow(u) : 'calendar', points: u?.gate_points ?? 0,
  gap: gapOf(u || {}), budget: u?.gate_budget ?? u?.gate_budget_set ?? DEFAULTS.budget, keep: u?.gate_keep_set ?? DEFAULTS.keep,
  keepDay: u?.gate_keep_day ?? DEFAULTS.keepDay, rate: u?.gate_rate ?? DEFAULTS.rate, start: u?.gate_start ?? DEFAULTS.start,
  under: u?.gate_under ?? DEFAULTS.under, pauseStart: u?.gate_pause_start ?? DEFAULTS.pauseStart, corner: u?.gate_corner ?? DEFAULTS.corner,
  freeDay: u?.gate_free_day ?? DEFAULTS.freeDay, freeHour: u?.gate_free_hour ?? DEFAULTS.freeHour })
