// The builds' own line on the board (the maintainer, 2026-10-14: "will builds still happen the whole week alongside with
// my own use?", then "A" to mockups/usage-builds-budget, with a 40 % budget; 2026-10-19: "controlling the rate of
// change for the usage build line would be nice"; the gate itself: usage/budget.py). In budget and rate mode (gate.json's
// "mode") the builds have a line of their own, from a start point at a slope (gate.ts ownLine): the budget's runs from 0
// where the pace line starts to the budget at the reset, the rate's from their use at the day's start by the rate over
// the day. They wait while their own use is over it; the maintainer's own sessions and PR Watch's never wait. The week from now: you
// and PR Watch at this week's pace, the builds along their line (flat while they wait, then on it; under it, at their
// usual pace up to it; in the week's last 12 h at their usual pace); where it reaches 100 % the week runs out. They go
// on where the next build's room comes (dayroom.ts nextOn: one time in every view), else where their line reaches them. The
// queue's pause lines (forecast.ts) and the Day view's room (dayroom.ts) go by the builds' line too. x in % of the
// week's time, y in % of the week used, as weekchart.ts. Pure, no $.
import type { At } from './chart.ts'
import { allowedOf, buildsOf, FREE_MS, gateOf, lineAt, ownLine, ownMode, paceMs, STEP_MS, WEEK_MS } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { iso } from './reader/clock.ts'
import { climbRate, zigzag, type Zig } from './zigzag.ts'

const HOUR = 100 / 168                                 // an hour, in % of the week's time
const ON = 1e-6                                        // this near their line, in % of the week, is on it

export type Plan = {
  line: [At, At]                                       // the builds' line, from its start to the reset (a rate's: to its day's end)
  builds: At[]                                         // their own use so far (usage.py --series)
  dot: At                                              // their use now
  path: At[]                                           // the week from now, the last point where it ends
  out: number | null                                   // where the week runs out; null when not before the reset, or out already
  waits: boolean                                       // the builds wait now: over their line
  back: At | null                                      // where they go on: where the next build's room comes (u.gate_next, dayroom.ts
  // nextOn), else where their line reaches their use; null when they do not wait, or not before the week's last 12 h
  at: number | null                                    // that go-on in ms when the next build's room gave it, not rounded (usage.py's)
  share: number | null                                 // their line there, % of the week; null when only the week's last 12 h let them
  free: boolean                                        // they go on only as the week's last 12 h start
  others: number                                       // you and PR Watch together, % of the week a day, at this week's pace
}

// The builds' way from `from` (their dot) to the reset: flat while over their `line`, then on it; under it, at `rate`
// (% of the week used per % of its time) up to it; past `opens` (the week's last 12 h) or with the gate off, at `rate`
function buildsPath(from: At, line: (x: number) => number, slope: number, rate: number, opens: number, on: boolean): At[] {
  const way: At[] = [from]
  let [x, y] = from
  if (on && x < opens) {
    if (y > line(x) + ON) x = Math.min(slope > 0 ? x + (y - line(x)) / slope : Infinity, opens, 100)   // flat till it is reached
    else if (rate > slope) {
      const to = Math.min(x + (line(x) - y) / (rate - slope), opens, 100)                             // up to the line
      y += rate * (to - x)
      x = to
    } else {
      y += rate * (Math.min(opens, 100) - x)
      x = Math.min(opens, 100)
    }
    way.push([x, y])
    if (x < Math.min(opens, 100) && Math.abs(y - line(x)) < ON) way.push([(x = Math.min(opens, 100)), (y = line(x))])   // on it
  }
  if (x < 100) way.push([100, y + rate * (100 - x)])
  return way
}

// The budget's numbers for the week chart and the card; null outside budget mode or with no week read
export function budgetPlan(s: WeekSeries, u: Usage): Plan | null {
  const own0 = ownLine(u)
  const now = s.points[s.points.length - 1]
  if (!own0 || !now) return null
  const [xn, total] = now
  const slope = own0.slope
  const line = (x: number) => lineAt(own0, x)
  const builds = (s.builds ?? []) as At[]
  const own = builds.length ? builds[builds.length - 1]![1] : buildsOf(u)
  const others = xn > s.from ? Math.max(0, total - own) / (xn - s.from) : 0   // % used per % of time
  const rate = (builds.length > 1 ? climbRate({ points: builds }) ?? 0 : 0) / HOUR
  const on = gateOf(u).on
  const way = buildsPath([xn, own], line, slope, rate, s.opens, on)
  const waits = on && xn < s.opens && own > line(xn) + ON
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
  const back = go && (next || (go[0] < s.opens && Math.abs(go[1] - line(go[0])) < ON)) ? go : null
  const to = own0.end ?? 100
  return { line: [[own0.x0, own0.y0], [to, line(to)]], builds, dot: [xn, own], path, out: out != null && out > xn ? out : null, waits,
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

// When the builds' line reaches <used> %, in ms, not rounded, as usage.py's gate says a build's room comes; null when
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
