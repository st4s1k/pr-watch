// The gate's room at now, for the Usage card's Day chart (the maintainer, 2026-10-13: "would be nice to see the
// hysteresis visualized in the chart", then "the mockup looks fine for now"): what the builds running still spend and
// the next build's cost, in % of the week, as the runners' gate counts them (gateroom.ts); whether that build fits
// under the pause line now, and when its room comes when it does not, as usage.py's gate says it. Only with the
// resume line off: with it on, the gate counts no cost (the maintainer, 2026-10-14: "only show next build fits if
// resume is off, disable that fit check when resume is on"). In budget mode (budget.ts) always, against the builds' own
// line: their own use, the builds running and the next one's cost under it, and the week under 100 %. Pure, no $.
import { allowedAt, reachesAt } from './budget.ts'
import { budgetOf, buildsOf, calendarOf, gateOf, pauseAt, resumeOn, roomAt, usedOf } from './gate.ts'
import { fits, inFlight } from './gateroom.ts'
import { QUEUES, turnLists, type QueueKey } from './lists.ts'
import type { BoardData, QueueItem } from './model.ts'
import { queuesOf } from './reader/expected.ts'

// running: what the builds in flight still spend; cost: the next build's, both in % of the week; minutes: how long it
// is expected to take (null when not known); fits: the week used and both at or under the pause line now; at: when its
// room comes, in ms (null when it fits, or from the week's last 12 h on); opens: where the week's last 12 h start
// ("Sun 20:00"), no pause from then; budget: against the builds' own line (the words say so)
export type Room = { running: number; cost: number; minutes: number | null; fits: boolean; at: number | null; opens: string
  budget?: true }

// The next build the gate looks at: the first waiting item of a runner with no build in flight (it asks the gate
// now), else the first waiting item of any, in the runners' order; null when none waits
export function nextBuild(lists: Record<QueueKey, QueueItem[]>): QueueItem | null {
  const lanes = QUEUES.map((k) => ({ next: lists[k].find((i) => !i.building), idle: !lists[k].some((i) => i.building) }))
  return (lanes.find((l) => l.next && l.idle) || lanes.find((l) => l.next))?.next || null
}

// The room at now, from the week used as the gate reads it (the hours' last point, in hundredths; the card's % is
// whole); null with the gate off or not pausing (the week's last 12 h), the week's unit not known, or no next build in
// a runner that takes turns (lists.ts)
export function roomOf(d: BoardData | null): Room | null {
  const u = d?.usage
  const unit = u?.week_unit
  const next = nextBuild(turnLists(d))
  if (d && u && unit && next && budgetOf(u) != null) return budgetRoom(d, u, unit, next)
  const pause = u ? pauseAt(u, 0) : null
  if (!d || !u || !unit || !next || pause == null || resumeOn(u) || !gateOf({ ...u, calendar: calendarOf(u) }).pauses) return null
  const [running, cost] = [inFlight(queuesOf(d)) / unit, (next.cost || 0) / unit]
  const used = u.series?.points[u.series.points.length - 1]?.[1] ?? usedOf(u)
  const room = fits(used + running, cost, pause)
  return { running, cost, minutes: next.minutes ?? null, fits: room, at: room ? null : roomAt(u, used + running + cost), opens: u.gate_opens || '' }
}

// Budget mode: the room under the builds' own line now, and the week under 100 %; null with the gate off or in the
// week's last 12 h
function budgetRoom(d: BoardData, u: NonNullable<BoardData['usage']>, unit: number, next: QueueItem): Room | null {
  const allowed = allowedAt(u, 0)
  if (allowed == null || !gateOf(u).on || u.gate_free) return null
  const [running, cost] = [inFlight(queuesOf(d)) / unit, (next.cost || 0) / unit]
  const [own, used] = [buildsOf(u), u.series?.points[u.series.points.length - 1]?.[1] ?? usedOf(u)]
  const room = own + running + cost <= allowed && used + running + cost <= 100
  return { running, cost, minutes: next.minutes ?? null, fits: room, at: room ? null : reachesAt(u, own + running + cost),
    opens: u.gate_opens || '', budget: true }
}
