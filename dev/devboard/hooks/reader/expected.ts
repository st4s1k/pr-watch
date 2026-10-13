// What each queued item is expected to cost (the maintainer, 2026-10-10: "based on estimated build time, do we have
// such estimates?"): the middle own cost of the last 10 builds of its size and kind, else of its size, else of all
// (buildcosts.ts), in M units and in ≈ % of the 5-hour window; the item being built also what it spent so far. For the
// fade under each queue (../forecast.ts). Pure, no $.
import type { QueueKey } from '../lists.ts'
import type { BoardData, QueueItem } from '../model.ts'
import type { Built } from './buildcosts.ts'
import { median, round } from './clock.ts'

const LAST = 10

// The middle cost of the last builds like it, M units; null with no build to go by
export function expected(builds: Built[], size: string, kind: string): number | null {
  const likeIt = [(b: Built) => !!size && b.size === size && b.kind === kind, (b: Built) => !!size && b.size === size, () => true]
  for (const like of likeIt) {
    const found = builds.filter(like).slice(-LAST)
    if (found.length) return round(median(found.map((b) => b.units)), 2)
  }
  return null
}

// The tools runner's build session that runs now, if one does
export const toolsBuildOf = (d: BoardData) => d.sessions?.runner.find((s) => s.lane === 'tools' && s.label === 'build')

// A queue's items and its runner's build session now (what it spent, how long it ran); over: its build is over, the
// tools' item in its check (it spent all of its cost and ran all of its time)
type Lane = { lane: QueueKey; items?: QueueItem[]; build?: { cost?: number | null; minutes: number } | null; over?: boolean }

// The three queues, each with its runner's build in flight: for what the items cost and how long they take
export function queuesOf(d: BoardData): Lane[] {
  const toolsBuild = toolsBuildOf(d)
  return [
    { lane: 'queue', items: d.queue?.next, build: d.building },
    { lane: 'bugs', items: d.bugs?.queue?.next, build: d.bugs?.building },
    { lane: 'tools', items: d.tools?.queue?.next, build: toolsBuild, over: !toolsBuild && d.tools?.flight?.stage === 'check' },
  ]
}

// Each item of the three queues with its expected cost (and ≈ % of the window, when it is calibrated); the item being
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
