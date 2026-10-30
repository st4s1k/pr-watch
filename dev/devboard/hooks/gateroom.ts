// The usage gate's room (the maintainer, 2026-10-13: "how about hysteresis, in devboard and pr watch?", then "yes" to
// room for the next build rather than a fixed band): a build starts only when the week used, what the builds running
// still spend and its own cost fit under the pause line. The board's pause line (forecast.ts) and the runners' gate
// (usage --gate --cost --running, its figures from gateRoom below) both go by it, so they never differ. Pure, no $.
import type { QueueKey } from './lists.ts'
import type { BoardData, QueueItem } from './model.ts'
import { queuesOf } from './reader/expected.ts'
import { laneBy } from './reader/lanetable.ts'
import { onAgy, type Lane } from './settings.ts'

// What a build in flight still spends, M units: its cost less what it spent; past its cost a quarter of it more
export function stillSpends(i: QueueItem) {
  const cost = i.cost || 0
  return Math.max(cost - (i.spent || 0), cost / 4)
}

// What the builds in flight in `lanes` still spend, M units
export const inFlight = (lanes: { items?: QueueItem[] }[]) =>
  lanes.flatMap((l) => (l.items || []).filter((i) => i.building)).reduce((sum, i) => sum + stillSpends(i), 0)

// The queues whose runner spends the Claude week: one on Antigravity spends none of it
export const spending = (d: BoardData, now = new Date()) =>
  queuesOf(d).filter((l) => !onAgy(d, laneBy('state', l.lane)!.env as Lane, now))

// A build fits: the use before it (the builds running included) plus its cost at or under the room left under the
// pause line; any one unit for all three. usage.ts's gate() says the same for the runners
export const fits = (before: number, cost: number, room: number) => before + cost <= room

// A runner's claim on room: the item its gate let go, its cost (M units) and when (ISO). Between the gate and its
// build session the runner grooms, fetches and waits for its ship, minutes in which no build of it shows: the claim
// counts for the other runners until that item builds or leaves its list, at most CLAIM_MS
export type Claim = { title: string; cost: number; at: string }
export type Claims = Partial<Record<QueueKey, Claim>>
const CLAIM_MS = 60 * 60000

// What a runner hands usage --gate before its next build, in % of the week: that build's cost (its item's figure,
// reader/expected.ts: its size and kind, else its size; one part of an item built in parts) and what the builds
// running in the other runners still spend, their claims too (a runner on Antigravity adds none: its builds are not
// the Claude week's); and the claim it leaves when the gate lets it go. No
// figures when the week's unit is not known: the gate looks at the week alone
export function gateRoom(d: BoardData, lane: QueueKey, claims: Claims, now: Date): { args: string[]; claim: Claim | null } {
  const unit = d.usage?.week_unit
  if (!unit) return { args: [], claim: null }
  const agy = (key: QueueKey) => onAgy(d, laneBy('state', key)!.env as Lane, now)   // an Antigravity build spends nothing of the Claude week
  const lanes = queuesOf(d).filter((l) => l.lane !== lane && !agy(l.lane))
  const next = queuesOf(d).find((l) => l.lane === lane)?.items?.find((i) => !i.building)
  const building = inFlight(lanes)
  const waiting = (l: (typeof lanes)[number]) => {   // a claim the other runner's build does not show yet
    const c = claims[l.lane]
    if (!c || !(now.getTime() - Date.parse(c.at) < CLAIM_MS)) return 0
    return (l.items || []).some((i) => i.title === c.title && !i.building) ? Number(c.cost) || 0 : 0
  }
  const claimed = lanes.reduce((sum, l) => sum + waiting(l), 0)
  const pct = (units: number) => String(Math.round(units / unit * 1000) / 1000)
  const cost = next?.cost || 0
  return { args: ['--cost', pct(cost), '--running', pct(building + claimed)],
    claim: next ? { title: next.title, cost, at: now.toISOString() } : null }
}
