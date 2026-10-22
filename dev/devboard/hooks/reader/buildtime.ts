// How long each queued item's build is expected to take, for the queues' pause line (../forecast.ts; the maintainer,
// 2026-10-13: "ok" to each item's expected start, the line only where use is still above it then): past builds of its
// size and kind, else of its size (expected.ts minutesOf), else its runner's usual build (shipping.ts buildMinutes:
// the middle of its last 10 builds), as the In flight card's "of ~N min"; the item being built also how long it ran so
// far (the tools' one in its check: all of it). Pure, no $.
import type { QueueKey } from '../lists.ts'
import type { BoardData } from '../model.ts'
import type { Built } from './buildcosts.ts'
import { minutesOf, queuesOf } from './expected.ts'

// Each runner's usual build, minutes; null with no build to go by
export type Usual = Partial<Record<QueueKey, number | null>>

// Each item of the three queues with how long builds like it take; the item being built with how long it ran
export function timed(d: BoardData, usual: Usual, builds: Built[] = []) {
  for (const { lane, items, build, over } of queuesOf(d)) {
    for (const i of items || []) {
      const minutes = minutesOf(builds, i.size, i.kind) ?? usual[lane]
      if (!minutes) continue
      i.minutes = minutes
      if (i.building) i.ran = over ? minutes : build?.minutes || 0
    }
  }
}
