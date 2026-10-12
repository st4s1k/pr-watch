// What each queued item is expected to cost (the maintainer, 2026-10-10: "based on estimated build time, do we have
// such estimates?"): the middle own cost of the last 10 builds of its size and kind, else of its size, else of all
// (buildcosts.ts), in M units and in ≈ % of the 5-hour window; the item being built also what it spent so far. For the
// fade under each queue (../forecast.ts). Pure, no $.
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

// Each item of the three queues with its expected cost (and ≈ % of the window, when it is calibrated); the item being
// built with what its session spent so far (the tools' one in its check: all of it)
export function price(d: BoardData, builds: Built[]) {
  const toolsBuild = toolsBuildOf(d)
  const checked = !toolsBuild && d.tools?.flight?.stage === 'check'
  const lanes: [QueueItem[] | undefined, (cost: number) => number][] = [
    [d.queue?.next, () => d.building?.cost || 0],
    [d.bugs?.queue?.next, () => d.bugs?.building?.cost || 0],
    [d.tools?.queue?.next, (cost) => (checked ? cost : toolsBuild?.cost || 0)],
  ]
  const unit = d.usage?.window_unit
  for (const [items, spent] of lanes) {
    for (const i of items || []) {
      const cost = expected(builds, i.size, i.kind)
      if (cost === null) continue
      i.cost = cost
      if (unit) i.window_pct = round(cost / unit, 1)
      if (i.building) i.spent = spent(cost)
    }
  }
}
