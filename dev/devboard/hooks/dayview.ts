// The Usage card's Day view, its numbers (the maintainer, 2026-10-12: "can this chart have another view for the week -
// day, this way I could estimate visually when my usage runs out and the segments would be more granular with hours").
// The week's day that holds now, from the reset's hour to the same hour next day; its height from the day's first value
// down to 10 % up to the pause line at the day's end up to 10 % (with none there, the day's highest drawn point: the
// gate off, its own modes; seen squashed at the foot, 2026-10-20); the zig-zag from now (zigzag.ts: this week's usual
// pace, waiting at each pause; the maintainer, 2026-10-14, "B": one estimate in both views) and where it first meets
// the pause line, or 100 % where there is none (the gate off, past its end), when that is within the day; the gate's room
// at now on the dot (dayroom.ts), the height up to its top, and the ring where builds go on for it. x in % of the
// week's time, y in % of the week used, as the week's chart (weekchart.ts); where builds stop for the share you keep
// (gate.ts keepLine), drawn when it is within the day's height. Where the zig-zag first meets the pause line is also the
// queues' pause line's "from" time (forecast.ts). In budget mode (budget.ts) the builds' line and their own use within
// the day, the height down to them too, as the week's chart draws them. Pure, no $.
import { budgetPlan, weekPath } from './budget.ts'
import { cutAt, heightAt, type At } from './chart.ts'
import type { Room } from './dayroom.ts'
import { keepLine, STEP_MS } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { iso } from './reader/clock.ts'
import { pauseLine, resumeLine } from './weekchart.ts'
import { turnOf, type Zig } from './zigzag.ts'

// The chart the card draws, its dropdown's pick: the week or the day; kept across reloads (listsio.ts)
// (the maintainer, 2026-10-14: "I want to be able to switch between ghostty and regular view": Bar, the one-row bar)
export type Chart = 'week' | 'day' | 'bar'
export const CHARTS: { value: Chart; label: string }[] = [{ value: 'week', label: 'Week' }, { value: 'day', label: 'Day' }, { value: 'bar', label: 'Bar' }]
export const chartOf = (kept: unknown): Chart => (kept === 'day' || kept === 'bar' ? kept : 'week')

export const HOUR_MS = 3600 * 1000
const WEEK_MS = 168 * HOUR_MS
export const HOUR = 100 / 168                          // an hour, in % of the week
const DAY = 24 * HOUR

// The zig-zag's next turn, in ms to the nearest 10 minutes: when builds pause (null while they wait now), how long they
// wait (hours; null with no gap), when they go on (null when they ride the pause line, or not before the reset)
export type Turn = { pause: number | null; wait: number | null; on: number | null }

// Budget mode, within the day: the builds' line (a path for each piece of it), their own use and their dot now (budget.ts)
export type Builds = { line: At[][]; used: At[]; dot: At }

export type Day = {
  from: number                                         // the day's first hour, in % of the week
  to: number                                           // the same hour next day
  start: number                                        // the day's first hour, in ms
  low: number                                          // the chart's foot, in % of the week used
  high: number                                         // its top
  used: At[]                                           // what was used within the day, the last one now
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
  keep: number | null                                  // where builds stop for the share you keep, % of the week used; null with none
  builds: Builds | null                                // budget mode only
}

// The week used at `x`, from the points around it (the first or the last one outside them)
export const usedAt = heightAt

// The week's day that holds `x` (now, in % of the week), for a week that started at `start` (ms): its first hour is
// the week's start to the nearest hour of this Mac's clock plus whole days; the first day before that hour, the last
// one after the next
export function dayWindow(start: number, x: number) {
  const at = new Date(start)
  const past = (at.getMinutes() * 60 + at.getSeconds()) * 1000 + at.getMilliseconds()
  const first = start - past + (past >= HOUR_MS / 2 ? HOUR_MS : 0)
  const off = ((first - start) / WEEK_MS) * 100
  const d = Math.max(0, Math.min(6, Math.floor((x - off) / DAY)))
  return { from: off + d * DAY, to: off + (d + 1) * DAY, start: first + d * 24 * HOUR_MS }
}

const down10 = (n: number) => Math.floor(n / 10 + 1e-9) * 10
const up10 = (n: number) => Math.ceil(n / 10 - 1e-9) * 10

// The points from `from` on, the first one where the day starts when they began before it
const inDay = (points: At[], from: number): At[] =>
  [...(points.length && points[0]![0] < from ? [[from, usedAt(points, from)] as At] : []), ...points.filter(([x]) => x >= from)]

// The builds' line and use within the day, from where the pace line starts; null outside budget mode
function buildsIn(s: WeekSeries, u: Usage, from: number, to: number): Builds | null {
  const plan = budgetPlan(s, u)
  const a = Math.max(from, s.from)
  const line = plan ? plan.line.map((piece) => cutAt(piece, a, to)).filter((piece) => piece.length) : []
  return plan && a < to ? { line, used: inDay(plan.builds, from), dot: plan.dot } : null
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
// it), one figure. Null without the week's start (a series read before usage.py said it) or a point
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
// where builds pause while that line runs, then 100 %: the gate off, the week's last 12 h, a pause point past 100 %
export function dayOf(s: WeekSeries, u: Usage, room: Room | null = null): Day | null {
  const wait = waitOf(s, u)
  if (!wait) return null
  const { z, over, start } = wait
  const points = s.points as At[]
  const now = points[points.length - 1]!
  const { from, to, start: first } = dayWindow(start, now[0])
  const used = inDay(points, from)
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
  const builds = buildsIn(s, u, from, to)
  const low = down10(Math.min(used[0]![1], ...(builds ? [...builds.line.flatMap((piece) => piece.map(([, y]) => y)), builds.dot[1], ...builds.used.map(([, y]) => y)] : [])))
  const line = pauses && a < b ? cutAt(pauses, a, b) : null
  const resume = resumes && a < rb ? cutAt(resumes, a, rb) : null
  const zig = upTo(z?.path ?? [now], to)
  const drawn = [...used, ...zig, [to, calendar(to)] as At, ...(line ?? []), ...(resume ?? []),
    ...(builds ? [...builds.line.flat(), ...builds.used, builds.dot] : [])]
  // the pause line at the day's end; with none there (the gate off, its own modes, the line ended), what the day draws
  const top = pauses && to <= full ? heightAt(pauses, to) : Math.max(...drawn.map(([, y]) => y))
  const roomTop = now[1] + (room ? room.running + room.cost : 0)
  const goes = room?.at != null ? ((room.at - start) / WEEK_MS) * 100 : null
  return { from, to, start: first, low, high: Math.max(low + 10, Math.min(100, up10(Math.max(top, roomTop)))), used,
    calendar: [[a, calendar(a)], [to, calendar(to)]],
    pause: over ? now[1] < 100 : cross ? met === z!.meets : !!pauses && now[0] <= full,
    line, resume, over, held: over && now[1] < 100 && !!u.gate_held, cross,
    at: cross ? ms(cross[0]) : null,
    zig, room, ring: goes != null && goes <= to ? [goes, roomTop] : null,
    rate: z?.rate ?? null, turn, back: onAt && onAt[0] <= to ? onAt : null, keep: keepLine(u), builds }
}
