// The Usage card's Day view, its numbers (the maintainer, 2026-10-12: "can this chart have another view for the week -
// day, this way I could estimate visually when my usage runs out and the segments would be more granular with hours").
// The week's day that holds now, from the reset's hour to the same hour next day; its height from the day's first value
// down to 10 % up to the pause line at the day's end up to 10 %; the last 3 h's pace from now up to where it meets the
// pause line, or 100 % where there is none (the gate off, past its end), when that is within the day; the gate's room
// at now on the dot (dayroom.ts), the height up to its top, and the ring where builds go on for it. x in % of the
// week's time, y in % of the week used, as the week's chart (weekchart.ts). Pure, no $.
import type { At } from './chart.ts'
import type { Room } from './dayroom.ts'
import type { Usage, WeekSeries } from './model.ts'
import { iso } from './reader/clock.ts'
import { pauseLine } from './weekchart.ts'

// The chart the card draws, its dropdown's pick: the week or the day; kept across reloads (listsio.ts)
export type Chart = 'week' | 'day'
export const CHARTS: { value: Chart; label: string }[] = [{ value: 'week', label: 'Week' }, { value: 'day', label: 'Day' }]
export const chartOf = (kept: unknown): Chart => (kept === 'day' ? 'day' : 'week')

export const HOUR_MS = 3600 * 1000
const WEEK_MS = 168 * HOUR_MS
export const HOUR = 100 / 168                          // an hour, in % of the week
const DAY = 24 * HOUR
const PACE_HOURS = 3                                   // the pace: what the last 3 h used
const STEP_MS = 15 * 60 * 1000                         // when the pace meets the line, to the nearest quarter hour

export type Day = {
  from: number                                         // the day's first hour, in % of the week
  to: number                                           // the same hour next day
  start: number                                        // the day's first hour, in ms
  low: number                                          // the chart's foot, in % of the week used
  high: number                                         // its top
  used: At[]                                           // what was used within the day, the last one now
  calendar: [At, At]                                   // the calendar within the day
  pause: boolean                                       // the line the pace meets is where builds pause; else 100 %
  line: [At, At] | null                                // where builds pause within the day; null with the gate off
  over: boolean                                        // the week is at or past that line now
  cross: At | null                                     // where the pace meets it within the day
  at: number | null                                    // and when, in ms, to the nearest quarter hour
  end: At                                              // where the pace's line ends: where it meets, else the day's end
  room: Room | null                                    // the gate's room at now: the builds running, then the next one
  ring: At | null                                      // where builds go on for it, at its top, within the day; null when it fits
}

// The week used at `x`, from the points around it (the first or the last one outside them)
export function usedAt(points: At[], x: number) {
  const after = points.findIndex(([px]) => px >= x)
  if (after < 0) return points[points.length - 1]![1]
  if (after === 0) return points[0]![1]
  const [[x0, y0], [x1, y1]] = [points[after - 1]!, points[after]!]
  return x1 === x0 ? y1 : y0 + ((y1 - y0) * (x - x0)) / (x1 - x0)
}

// The last 3 h's pace, in % of the week used per % of its time: from 3 h before now, or from the first point when the
// hours start later (a refill); 0 with no time between
export function paceOf(points: At[]) {
  const [xn, yn] = points[points.length - 1]!
  const x = Math.max(points[0]![0], xn - PACE_HOURS * HOUR)
  return xn > x ? (yn - usedAt(points, x)) / (xn - x) : 0
}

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

// A line's height at `x`
const on = ([[x0, y0], [x1, y1]]: [At, At], x: number) => y0 + ((x - x0) * (y1 - y0)) / (x1 - x0)

// Where the pace from `now` first meets the line from `a` to `b`: where the line starts when the pace is already at
// or past it there (now: the week is past it); null when the pace does not climb faster, or the line ends first
function meets([xn, yn]: At, pace: number, line: [At, At]): At | null {
  const [[x0, y0], [x1, y1]] = line
  const slope = (y1 - y0) / (x1 - x0)
  const xs = Math.max(xn, x0)
  const gap = on(line, xs) - (yn + pace * (xs - xn))
  if (xs > x1) return null
  if (gap <= 0) return [xs, on(line, xs)]
  const x = xs + gap / (pace - slope)
  return pace > slope && x <= x1 ? [x, on(line, x)] : null
}

// The day as the chart draws it, with the gate's room at now when there is one; null without the week's start (a
// series read before usage.py said it). The pace meets where builds pause while that line runs, then 100 %: the gate
// off, the week's last 12 h, a pause point past 100 %
export function dayOf(s: WeekSeries, u: Usage, room: Room | null = null): Day | null {
  const start = iso(s.start)?.getTime()
  const points = s.points as At[]
  if (start == null || !points.length) return null
  const now = points[points.length - 1]!
  const { from, to, start: first } = dayWindow(start, now[0])
  const used: At[] = [...(points[0]![0] < from ? [[from, usedAt(points, from)] as At] : []), ...points.filter(([x]) => x >= from)]
  const pauses = pauseLine(s, u)
  const full = pauses ? pauses[1][0] : s.from                           // where 100 % is the line
  const hundred: [At, At] = [[full, 100], [Math.max(to, full + 1), 100]]
  const lines = [...(pauses ? [{ line: pauses, pause: true }] : []), { line: hundred, pause: false }]
  const pace = paceOf(points)
  const hit = lines.map((l) => ({ ...l, met: meets(now, pace, l.line) })).find((l) => l.met)
  const over = !!hit && hit.met![0] === now[0]
  const cross = hit && !over && hit.met![0] <= to ? hit.met : null
  const [a, b] = [Math.max(from, s.from), Math.min(to, full)]           // the day, from where the pace line starts
  const calendar = (x: number) => ((x - s.from) / (100 - s.from)) * 100
  const low = down10(used[0]![1])
  const top = pauses && to <= full ? on(pauses, to) : 100                 // the pause line at the day's end, else 100 %
  const roomTop = now[1] + (room ? room.running + room.cost : 0)
  const goes = room?.at != null ? ((room.at - start) / WEEK_MS) * 100 : null
  return { from, to, start: first, low, high: Math.max(low + 10, Math.min(100, up10(Math.max(top, roomTop)))), used,
    calendar: [[a, calendar(a)], [to, calendar(to)]], pause: hit && (over || cross) ? hit.pause : !!pauses && now[0] <= full,
    line: pauses && a < b ? [[a, on(pauses, a)], [b, on(pauses, b)]] : null, over, cross,
    at: cross ? Math.round((start + (cross[0] / 100) * WEEK_MS) / STEP_MS) * STEP_MS : null,
    end: cross || [to, now[1] + pace * (to - now[0])], room, ring: goes != null && goes <= to ? [goes, roomTop] : null }
}
