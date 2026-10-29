// What each queued item is expected to cost (the maintainer, 2026-10-10: "based on estimated build time, do we have
// such estimates?"): the middle own cost of the last 10 builds of its size and kind, else of its size, else of all
// (buildcosts.ts), in M units and in ≈ % of the 5-hour window; the item being built also what it spent so far. For the
// fade under each queue (../forecast.ts). How long it takes the same way, never of all builds (the maintainer,
// 2026-10-14: "yes" to an M bug's time from builds of its size, not the ~9 min of the bug runner's S builds). Pure, no $.
import type { QueueKey } from '../lists.ts'
import type { BoardData, QueueItem } from '../model.ts'
import type { Built } from './buildcosts.ts'
import { median, round } from './clock.ts'

const LAST = 10

// The builds like it, the closest first: of its size and kind, of its size, all
const likeIt = (size: string, kind: string) =>
  [(b: Built) => !!size && b.size === size && b.kind === kind, (b: Built) => !!size && b.size === size, () => true]

// The middle cost of the last builds like it, M units; null with no build to go by
export function expected(builds: Built[], size: string, kind: string): number | null {
  for (const like of likeIt(size, kind)) {
    const found = builds.filter(like).slice(-LAST)
    if (found.length) return round(median(found.map((b) => b.units)), 2)
  }
  return null
}

// How long the last builds like it took, the middle, minutes: of its size and kind, else of its size; null with none
// (its runner's usual build then, shipping.ts buildMinutes: an M is not an S)
export function minutesOf(builds: Built[], size: string, kind: string): number | null {
  const timed = builds.filter((b) => typeof b.minutes === 'number')
  for (const like of likeIt(size, kind).slice(0, 2)) {
    const found = timed.filter(like).slice(-LAST)
    if (found.length) return round(median(found.map((b) => b.minutes!)))
  }
  return null
}

// The tools runner's build session that runs now, if one does
export const toolsBuildOf = (d: BoardData) => d.sessions?.runner.find((s) => s.lane === 'tools' && s.label === 'build')

// A queue's items and its runner's build session now (what it spent, how long it ran); over: its build is over, the
// tools' item in its check (it spent all of its cost and ran all of its time)
type Lane = { lane: QueueKey; items?: QueueItem[]; build?: { cost?: number | null; minutes: number } | null; over?: boolean }

// The five queues, each with its runner's build in flight: for what the items cost and how long they take
export function queuesOf(d: BoardData): Lane[] {
  const toolsBuild = toolsBuildOf(d)
  return [
    { lane: 'queue', items: d.queue?.next, build: d.building },
    { lane: 'bugs', items: d.bugs?.queue?.next, build: d.bugs?.building },
    { lane: 'testfix', items: d.testfix?.queue?.next, build: d.testfix?.building },
    { lane: 'tools', items: d.tools?.queue?.next, build: toolsBuild, over: !toolsBuild && d.tools?.flight?.stage === 'check' },
    { lane: 'rust', items: d.rust?.queue?.next, build: d.rust?.building },
  ]
}

// Each item of the five queues with its expected cost (and ≈ % of the window, when it is calibrated); the item being
// built with what its session spent so far (the tools' one in its check: all of it)
export function price(d: BoardData, builds: Built[]) {
  const unit = d.usage?.window_unit
  for (const { items, build, over } of queuesOf(d)) {
    for (const i of items || []) {
      const cost = expected(builds, i.size, i.kind)
      if (cost === null) continue
      i.cost = cost
      if (unit) i.window_pct = round(cost / unit, 1)
      if (i.building) i.spent = over ? cost : build?.cost || 0
    }
  }
}
