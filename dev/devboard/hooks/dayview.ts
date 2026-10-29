// The Usage card's Day view, its numbers (the maintainer, 2026-10-12: "can this chart have another view for the week -
// day, this way I could estimate visually when my usage runs out and the segments would be more granular with hours").
// A day of the week, the one that holds now or a past one picked on the week chart (the maintainer, 2026-10-21: "I want
// to be able to hover on a day of the week, and zoom in on day view for that day"), from the reset's hour to the same
// hour next day; its height from 0 at the day's first hour (its own use, not a slice of the week: dayscale.ts) up to the
// day's use, or the highest point of today's zig-zag, room and ring; the zig-zag from now (zigzag.ts: this week's usual
// pace, waiting at each pause; the maintainer, 2026-10-14, "B": one estimate in both views) and where it first meets
// the pause line, or 100 % where there is none (the gate off, past its end), when that is within the day; the gate's room
// at now on the dot (dayroom.ts), the height up to its top, and the ring where builds go on for it. x in % of the
// week's time, y in % of the week used, as the week's chart (board-window/src/weekchart.rs); where builds stop for the share you keep
// (keepsteps.ts: a step up at each work day's end), drawn where it is within the day's height. Where the zig-zag first meets the pause line is also the
// queues' pause line's "from" time (forecast.ts). In budget mode (budget.ts) the builds' line and their own use within
// the day, the height down to them too, as the week's chart draws them. Pure, no $.
import { budgetPlan, weekPath } from './budget.ts'
import { cutAt, heightAt, type At } from './chart.ts'
import { allowedDay, dayWho } from './daybands.ts'
import { dayScaled } from './dayscale.ts'
import type { Room } from './dayroom.ts'
import { firstX, pauseY, shapeOf } from './curve.ts'
import { gateOf, ownMode, resumeOf, STEP_MS } from './gate.ts'
import { keepSteps, type Step, stepsIn } from './keepsteps.ts'
import type { Usage, WeekSeries } from './model.ts'
import { iso } from './reader/clock.ts'
import { turnOf, type Zig } from './zigzag.ts'

const STEP = 0.5                                       // x, in % of the week's time, between a curve's points

function gateLine(s: WeekSeries, u: Usage, drop: number): At[] | null {
  if (!gateOf(u).on || ownMode(u) || u.gate_points >= 100) return null
  const sh = shapeOf(u)
  const y = (x: number) => pauseY(sh, s.from, x, drop)
  const end = Math.min(s.opens, firstX((x) => y(x) >= 100, s.from, 100) ?? 100)
  if (end <= s.from) return null
  const path: At[] = []
  for (let x = s.from; x < end; x += STEP) path.push([x, y(x)])
  return [...path, [end, y(end)]]
}

// Where builds pause, from where the pace line starts up to the week's last 12 h (nothing pauses there) or to 100 %: the
// pause curve (curve.ts) as a path of points STEP apart; null with the gate off, or in budget mode
export const pauseLine = (s: WeekSeries, u: Usage) => gateLine(s, u, 0)
// Where builds go on after a wait (the resume line, `gap` under it), the same way; none without a gap or switched off
export const resumeLine = (s: WeekSeries, u: Usage) => (resumeOf(u) < u.gate_points ? gateLine(s, u, u.gate_points - resumeOf(u)) : null)

export const HOUR_MS = 3600 * 1000
const WEEK_MS = 168 * HOUR_MS
export const HOUR = 100 / 168                          // an hour, in % of the week
const DAY = 24 * HOUR

// The zig-zag's next turn, in ms to the nearest 10 minutes: when builds pause (null while they wait now), how long they
// wait (hours; null with no gap), when they go on (null when they ride the pause line, or not before the reset)
export type Turn = { pause: number | null; wait: number | null; on: number | null }

// Budget mode, within the day: the builds' line (a path for each piece of it), their own use and their dot now (budget.ts)
export type Builds = { line: At[][]; used: At[]; dot: At; base: number }   // base: their use at the day's first hour

export type Day = {
  today: boolean                                       // the day that holds now; else a past day picked on the week chart
  from: number                                         // the day's first hour, in % of the week
  to: number                                           // the same hour next day
  start: number                                        // the day's first hour, in ms
  low: number                                          // the chart's foot: 0, the day's first hour (dayscale.ts)
  high: number                                         // its top, in % of the week used since then
  base: number                                         // the week used at the day's first hour: what every height has taken off
  used: At[]                                           // what was used within the day, the last one now (a past day's: its last hour)
  calendar: [At, At]                                   // the calendar within the day
  pause: boolean                                       // the line the pace meets is where builds pause; else 100 %
  line: At[] | null                                    // where builds pause within the day, a path; null with the gate off
  resume: At[] | null                                  // where they go on after a wait, the same way; null with no gap
  over: boolean                                        // builds wait now (past that line, or for the resume line), or the week ran out
  held: boolean                                        // builds wait for the resume line, under the pause line
  cross: At | null                                     // where the zig-zag first meets it within the day
  at: number | null                                    // and when, in ms, to the nearest 10 minutes (gate.ts)
  zig: At[]                                            // the zig-zag within the day, from now
  room: Room | null                                    // the gate's room at now: the builds running, then the next one
  rate: number | null                                  // this week's usual pace, % of the week an hour (zigzag.ts)
  turn: Turn | null                                    // the zig-zag's next pause and go-on, any day; null with none
  back: At | null                                      // where builds go on after that wait, within the day
  ring: At | null                                      // where builds go on for it, at its top, within the day; null when it fits
  keep: Step[] | null                                  // where builds stop for the share you keep within the day (a step for each work day's end), % of the week used; null with none
  builds: Builds | null                                // budget mode only
  who: ReturnType<typeof dayWho>                       // the day's use by who: bands and hours (daybands.ts); null without PR Watch's course
  allowed: [At, At]                                    // what the week allows that day: from 0 at its first hour to the share at its end
}

// The week used at `x`, from the points around it (the first or the last one outside them)
export const usedAt = heightAt

// The reset's hour of the week that started at `start` (ms): the week's start to the nearest hour of this Mac's clock,
// and where that is in % of the week
function firstHour(start: number) {
  const at = new Date(start)
  const past = (at.getMinutes() * 60 + at.getSeconds()) * 1000 + at.getMilliseconds()
  const first = start - past + (past >= HOUR_MS / 2 ? HOUR_MS : 0)
  return { first, off: ((first - start) / WEEK_MS) * 100 }
}

// The week's day number `d` (0 to 6): from the reset's hour to the same hour next day
export function dayAt(start: number, d: number) {
  const { first, off } = firstHour(start)
  return { from: off + d * DAY, to: off + (d + 1) * DAY, start: first + d * 24 * HOUR_MS }
}

const dayNumber = (start: number, x: number) => Math.max(0, Math.min(6, Math.floor((x - firstHour(start).off) / DAY)))

// The week's day that holds `x` (now, in % of the week), for a week that started at `start` (ms): the first day before
// the reset's hour, the last one after the next
export const dayWindow = (start: number, x: number) => dayAt(start, dayNumber(start, x))

// The days the week chart offers: the week's first to the one that holds now (a day after now is not offered); with
// `firstX` (where the used course starts: after a refill), none that ended before it
export const daysOffered = (start: number, nowX: number, firstX = -Infinity) =>
  Array.from({ length: dayNumber(start, nowX) + 1 }, (_, d) => dayAt(start, d)).filter((d) => d.to > firstX)

// The points from `from` on, the first one where the day starts when they began before it
const inDay = (points: At[], from: number): At[] =>
  [...(points.length && points[0]![0] < from ? [[from, usedAt(points, from)] as At] : []), ...points.filter(([x]) => x >= from)]

// The builds' line and use within the day, from where the pace line starts; null outside budget mode
function buildsIn(s: WeekSeries, u: Usage, from: number, to: number, today: boolean): Builds | null {
  const plan = budgetPlan(s, u)
  const a = Math.max(from, s.from)
  const line = plan ? plan.line.map((piece) => cutAt(piece, a, to)).filter((piece) => piece.length) : []
  const used = plan ? upTo(inDay(plan.builds, from), to) : []
  return plan && a < to ? { line, used, dot: today ? plan.dot : used[used.length - 1] ?? plan.dot, base: plan.builds.length ? usedAt(plan.builds, from) : 0 } : null
}

// A path cut at `to`: its points up to there, and the point where it crosses it
function upTo(path: At[], to: number): At[] {
  const cut: At[] = []
  for (const [i, p] of path.entries()) {
    if (p[0] <= to) cut.push(p)
    else {
      const q = path[i - 1]
      if (q) cut.push([to, q[1] + ((p[1] - q[1]) * (to - q[0])) / (p[0] - q[0])])
      break
    }
  }
  return cut
}

// `x` % into the week that started at `start` (ms), in ms to the nearest 10 minutes (gate.ts)
const msAt = (start: number, x: number) => Math.round((start + (x / 100) * WEEK_MS) / STEP_MS) * STEP_MS

// When builds start to wait: the zig-zag (budget mode: the budget's forecast, budget.ts), whether they wait now (past
// the pause line, or for the resume line) or the week ran out, and when it first meets where builds pause, in ms to the
// nearest 10 minutes, any day (null when it does not, or while they wait now); the week's start and now, in ms. The Day
// view's pause time and the queues' pause line's "from" (forecast.ts; the maintainer, 2026-10-13: "y" to both times on
// it), one figure. Null without the week's start (a series read before usage.ts said it) or a point
export type Wait = { z: Zig | null; over: boolean; at: number | null; start: number; now: number }
export function waitOf(s: WeekSeries, u: Usage): Wait | null {
  const start = iso(s.start)?.getTime()
  const last = s.points[s.points.length - 1]
  if (start == null || !last) return null
  const z = weekPath(s, u)
  const over = last[1] >= 100 || !!z?.waits
  return { z, over, at: z && !over && z.meets != null ? msAt(start, z.meets) : null, start, now: start + (last[0] / 100) * WEEK_MS }
}

// The day as the chart draws it, with the gate's room at now when there is one; null as waitOf. The zig-zag meets
// where builds pause while that line runs, then 100 %: the gate off, the week's last 12 h, a pause point past 100 %.
// `pick`: a day's first hour in ms; a day of this week before today's gives that day (its use cut at its end; no
// zig-zag, room or turn), anything else gives today
export function dayOf(s: WeekSeries, u: Usage, room: Room | null = null, pick: number | null = null): Day | null {
  const wait = waitOf(s, u)
  if (!wait) return null
  const { start } = wait
  const points = s.points as At[]
  const now = points[points.length - 1]!
  const current = dayWindow(start, now[0])
  const past = pick != null && pick < current.start ? daysOffered(start, now[0], points[0]![0]).find((d) => d.start === pick) : undefined
  const today = !past
  const { from, to, start: first } = past ?? current
  const [z, over] = today ? [wait.z, wait.over] : [null, false]
  const used = upTo(inDay(points, from), to)
  const pauses = pauseLine(s, u)
  const full = pauses ? pauses[pauses.length - 1]![0] : s.from           // where 100 % is the line
  const met = z && !over ? z.meets ?? z.out : null                    // its first pause, else where it runs out
  const cross = met != null && met <= to ? z!.path.find(([x]) => x === met) ?? null : null
  const ms = (x: number) => msAt(start, x)
  const flat = (i: number) => {                                         // where the wait that starts at path[i] ends
    const [p, q] = [z?.path[i], z?.path[i + 1]]
    return p && q && q[0] > p[0] && q[1] === p[1] ? q : null
  }
  const at0 = z && !over && z.meets != null ? z.path.findIndex(([x]) => x === z.meets) : z?.waits ? 0 : -1
  const onAt = at0 >= 0 ? flat(at0) : null
  const turn: Turn | null = at0 < 0 || !z ? null
    : { pause: wait.at, wait: turnOf(s, u)?.wait ?? null, on: onAt ? ms(onAt[0]) : null }
  const [a, b] = [Math.max(from, s.from), Math.min(to, full)]           // the day, from where the pace line starts
  const resumes = resumeLine(s, u)
  const rb = resumes ? Math.min(to, resumes[resumes.length - 1]![0]) : a
  const calendar = (x: number) => ((x - s.from) / (100 - s.from)) * 100
  const builds = buildsIn(s, u, from, to, today)
  const line = pauses && a < b ? cutAt(pauses, a, b) : null
  const resume = resumes && a < rb ? cutAt(resumes, a, rb) : null
  const zig = today ? upTo(z?.path ?? [now], to) : []
  const here = today ? room : null
  const roomTop = now[1] + (here ? here.running + here.cost : 0)
  const goes = here?.at != null ? ((here.at - start) / WEEK_MS) * 100 : null
  const base = usedAt(points, from)
  const day: Day = { today, from, to, start: first, low: 0, high: 1, base, used,
    calendar: [[a, calendar(a)], [to, calendar(to)]],
    pause: !today ? !!pauses : over ? now[1] < 100 : cross ? met === z!.meets : !!pauses && now[0] <= full,
    line, resume, over, held: over && now[1] < 100 && !!u.gate_held, cross,
    at: cross ? ms(cross[0]) : null,
    zig, room: here, ring: goes != null && goes <= to ? [goes, roomTop] : null,
    rate: z?.rate ?? null, turn, back: onAt && onAt[0] <= to ? onAt : null, keep: stepsIn(keepSteps(s, u), from, to), builds,
    who: dayWho(s, from, to), allowed: [[from, 0], [to, allowedDay(base, from, to)]] }
  return dayScaled(day)
}

// The days of the series' week the chart offers, with their first hours in ms; none before it says when the week started
export function offered(s: WeekSeries) {
  const start = iso(s.start)?.getTime()
  const last = s.points[s.points.length - 1]
  return start == null || !last ? [] : daysOffered(start, last[0], s.points[0]![0])
}
