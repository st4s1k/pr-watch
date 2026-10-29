// The builds' own line on the board (the maintainer, 2026-10-14: "will builds still happen the whole week alongside with
// my own use?", then "A" to mockups/usage-builds-budget, with a 40 % budget; 2026-10-19: "controlling the rate of
// change for the usage build line would be nice"; the gate itself: usage/budget.ts). In budget and rate mode (gate.json's
// "mode") the builds have a line of their own, from a start point at a slope (gate.ts ownLine): the budget's runs from 0
// where the pace line starts to the budget at the reset, the rate's from their use at the day's start by the rate over
// the day, auto (daily)'s the same drawn in a piece for each recalculation (state/gate-pieces.json), auto's a curve from 0
// that turns into the calendar less a gap and is off from Fri 17:00 (curve.ts). They wait while their own use is over it; the maintainer's own sessions and PR Watch's never wait. The week from now: you
// and PR Watch at this week's pace, the builds along their line (flat while they wait, then on it; under it, at their
// usual pace up to it; in the week's last 12 h at their usual pace); where it reaches 100 % the week runs out. They go
// on where the next build's room comes (dayroom.ts nextOn: one time in every view), else where their line reaches them. The
// queue's pause lines (forecast.ts) and the Day view's room (dayroom.ts) go by the builds' line too. x in % of the
// week's time, y in % of the week used, as the window's week chart (board-window/src/weekchart.rs). Pure, no $.
import type { At } from './chart.ts'
import { firstX } from './curve.ts'
import { allowedOf, buildsOf, FREE_MS, gateOf, lineAt, modeNow, type OwnLine, ownLine, ownMode, paceMs, pieceX, STEP_MS, WEEK_MS } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { iso } from './reader/clock.ts'
import { climbRate, zigzag, type Zig } from './zigzag.ts'

const HOUR = 100 / 168                                 // an hour, in % of the week's time
const ON = 1e-6                                        // this near their line, in % of the week, is on it
const STEP = 0.5                                       // x, in % of the week's time, between the points of a curve drawn

export type Plan = {
  line: At[][]                                         // the builds' line, a path for each piece of it, from its start to the reset (a day line's: to its day's end)
  builds: At[]                                         // their own use so far (usage --series)
  dot: At                                              // their use now
  path: At[]                                           // the week from now, the last point where it ends
  out: number | null                                   // where the week runs out; null when not before the reset, or out already
  waits: boolean                                       // the builds wait now: over their line
  back: At | null                                      // where they go on: where the next build's room comes (u.gate_next, dayroom.ts
  // nextOn), else where their line reaches their use; null when they do not wait, or not before the week's last 12 h
  at: number | null                                    // that go-on in ms when the next build's room gave it, not rounded (usage.ts's)
  share: number | null                                 // their line there, % of the week; null when only the week's last 12 h let them
  free: boolean                                        // they go on only as the week's last 12 h start
  others: number                                       // you and PR Watch together, % of the week a day, at this week's pace
}

// Where their line gets up to `y` going on from `x`, to `cap`; Infinity when it does not
function lineReaches(own: OwnLine, x: number, y: number, cap: number) {
  if (own.at) return firstX((t) => own.at!(t) >= y, x, cap) ?? Infinity
  return own.slope > 0 ? x + (y - lineAt(own, x)) / own.slope : Infinity
}

// Where what they use, from (`x`, `y`) at `rate`, meets their line, to `cap`; Infinity when it does not
function meetsLine(own: OwnLine, x: number, y: number, rate: number, cap: number) {
  if (own.at) return firstX((t) => y + rate * (t - x) >= own.at!(t), x, cap) ?? Infinity
  return rate > own.slope ? x + (lineAt(own, x) - y) / (rate - own.slope) : Infinity
}

// The builds' way from `from` (their dot) to the reset: flat while over their `own` line, then on it; under it, at `rate`
// (% of the week used per % of its time) up to it; past `opens` (the week's last 12 h) or with the gate off, at `rate`
function buildsPath(from: At, own: OwnLine, rate: number, opens: number, on: boolean): At[] {
  const line = (x: number) => lineAt(own, x)
  const cap = Math.min(opens, 100)
  const way: At[] = [from]
  let [x, y] = from
  if (on && x < opens) {
    if (y > line(x) + ON) x = Math.min(lineReaches(own, x, y, opens), cap)                           // flat till it is reached
    else {
      const to = Math.min(meetsLine(own, x, y, rate, cap), cap)                                      // up to the line
      y += rate * (to - x)
      x = to
    }
    way.push([x, y])
    if (x < cap && Math.abs(y - line(x)) < ON) {                                                      // on it: along it to its end
      const end = Math.min(own.free ?? Infinity, cap)                                                // a curve's: where they are free
      if (own.at) for (let t = x + STEP; t < end; t += STEP) way.push([t, line(t)])
      way.push([(x = end), (y = line(own.free != null && end >= own.free ? end - ON : end))])
    }
  }
  if (x < 100) way.push([100, y + rate * (100 - x)])
  return way
}

// The builds' line as drawn, a path for each piece: a curve sampled to where the builds are free (then 100 %); auto (daily)'s
// each piece the gate kept (state/gate-pieces.json: each from its start to the next one's, the last to the day's end); else
// the one line
function linePieces(own: OwnLine, u: Usage): At[][] {
  if (own.at) {
    if (own.free != null && own.free <= own.x0) return [[[own.x0, 100], [100, 100]]]        // free before the line starts (a refill)
    const end = Math.min(own.free ?? Infinity, 100)
    const path: At[] = []
    for (let x = own.x0; x < end; x += STEP) path.push([x, own.at(x)])
    path.push([end, own.at(own.free != null && end >= own.free ? end - ON : end)])
    return [own.free != null && own.free < 100 ? [...path, [end, 100], [100, 100]] : path]
  }
  const to = own.end ?? 100
  const xs = (u.gate_pieces ?? []).map((p) => pieceX(u, p.at))
  const pieces = (u.gate_pieces ?? []).flatMap((p, i) => (xs[i] != null && (xs[i + 1] ?? to) > xs[i]! ? [{ from: xs[i]!, y0: p.y0, slope: (p.per_day * 7) / 100, to: xs[i + 1] ?? to }] : []))
  return pieces.length ? pieces.map((p) => [[p.from, p.y0], [p.to, p.y0 + p.slope * (p.to - p.from)]]) : [[[own.x0, own.y0], [to, lineAt(own, to)]]]
}

// The budget's numbers for the week chart and the card; null outside budget mode or with no week read
export function budgetPlan(s: WeekSeries, u: Usage): Plan | null {
  const own0 = ownLine(u)
  const now = s.points[s.points.length - 1]
  if (!own0 || !now) return null
  const [xn, total] = now
  const line = (x: number) => lineAt(own0, x)
  const opens = own0.at || modeNow(u) === 'auto-daily' ? 100 : s.opens   // the autos hold to the reset (usage.ts: no last-12-h exemption)
  const builds = (s.builds ?? []) as At[]
  const own = builds.length ? builds[builds.length - 1]![1] : buildsOf(u)
  const others = xn > s.from ? Math.max(0, total - own) / (xn - s.from) : 0   // % used per % of time
  const rate = (builds.length > 1 ? climbRate({ points: builds }) ?? 0 : 0) / HOUR
  const on = gateOf(u).on
  const way = buildsPath([xn, own], own0, rate, opens, on)
  const waits = on && xn < opens && own > line(xn) + ON
  const path: At[] = [[xn, total]]
  let out: number | null = null
  for (const [x, y] of total < 100 ? way.slice(1) : []) {
    const [x0, y0] = path[path.length - 1]!
    const y1 = total + others * (x - xn) + (y - own)
    if (y1 >= 100) {
      out = y1 === y0 ? x0 : x0 + ((100 - y0) * (x - x0)) / (y1 - y0)
      path.push([out, 100])
      break
    }
    path.push([x, y1])
  }
  const start = iso(s.start)?.getTime()
  const next = waits && start != null ? u.gate_next ?? null : null      // the next build's room: the one go-on (dayroom.ts)
  const go: At | null = !waits ? null : next ? [Math.max(xn, ((next.at - start!) / WEEK_MS) * 100), own] : way[1]!
  const back = go && (next || (go[0] < opens && Math.abs(go[1] - line(go[0])) < ON)) ? go : null
  return { line: linePieces(own0, u), builds, dot: [xn, own], path, out: out != null && out > xn ? out : null, waits,
    back, at: back && next ? next.at : null, share: back && !next?.free ? line(back[0]) : null, free: !!(back && next?.free),
    others: others * (100 / 7) }
}

// The week from now as the charts draw it: in budget and rate mode the plan's (it never waits nor meets a pause line: the
// builds do, on their own line), else the zig-zag (zigzag.ts). A rate's line goes on at today's slope past its day's end:
// tomorrow's starts again at the builds' real use, so the picture is an upper bound
export function weekPath(s: WeekSeries, u: Usage): Zig | null {
  if (!ownMode(u)) return zigzag(s, u)
  const plan = budgetPlan(s, u)
  return plan && { rate: climbRate(s) ?? 0, path: plan.path, out: plan.out, meets: null, waits: false, back: null }
}

// The builds' line <minutes> after the read, % of the week; null from the week's last 12 h on (nothing waits then).
// With no pace line read, the line now, as it stays
export function allowedAt(u: Usage, minutes: number): number | null {
  const [l, own] = [paceMs(u), ownLine(u)]
  if (!own || !l) return allowedOf(u)
  const at = l.now + minutes * 60000
  return at < l.to - FREE_MS ? lineAt(own, ((at - (l.to - WEEK_MS)) / WEEK_MS) * 100) : null
}

// When the builds' line reaches <used> %, in ms, not rounded, as usage.ts's gate says a build's room comes; null when
// it does not before the week's last 12 h, or with no pace line read (a rate's, past its day's end: the next day's line
// starts at their use, so what the next build needs climbs from there)
export function reachesAt(u: Usage, used: number): number | null {
  const [l, own] = [paceMs(u), ownLine(u)]
  if (!l || !own || own.slope <= 0) return null
  let x = own.x0 + Math.max(0, used - own.y0) / own.slope
  if (own.end != null && x > own.end) x = own.end + Math.max(0, used - buildsOf(u)) / own.slope   // the next day's line climbs what is still needed
  const at = l.to - WEEK_MS + (x / 100) * WEEK_MS
  return at < l.to - FREE_MS ? at : null
}

// The same to the nearest 10 minutes, not before <start> minutes after the read: when a build that starts then with
// <used> % used by the builds goes on
export function budgetGoOn(u: Usage, used: number, start = 0): Date | null {
  const [at, l] = [reachesAt(u, used), paceMs(u)]
  if (at == null || !l) return null
  const step = Math.max(Math.round(at / STEP_MS), Math.ceil((l.now + start * 60000) / STEP_MS)) * STEP_MS
  return step < l.to - FREE_MS ? new Date(step) : null
}
