// How long each queued item's build is expected to take, for the queues' pause line (../forecast.ts; the maintainer,
// 2026-10-13: "ok" to each item's expected start, the line only where use is still above it then): its runner's usual
// build, the In flight card's "of ~N min" (shipping.ts buildMinutes: the middle of its last 10 builds); the item being
// built also how long it ran so far (the tools' one in its check: all of it). Pure, no $.
import type { QueueKey } from '../lists.ts'
import type { BoardData } from '../model.ts'
import { queuesOf } from './expected.ts'

// Each runner's usual build, minutes; null with no build to go by
export type Usual = Record<QueueKey, number | null>

// Each item of the three queues with its runner's usual build; the item being built with how long it ran
export function timed(d: BoardData, usual: Usual) {
  for (const { lane, items, build, over } of queuesOf(d)) {
    const minutes = usual[lane]
    if (!minutes) continue
    for (const i of items || []) {
      i.minutes = minutes
      if (i.building) i.ran = over ? minutes : build?.minutes || 0
    }
  }
}
