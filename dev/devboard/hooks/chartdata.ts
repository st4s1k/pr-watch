// The chart's numbers the board window draws and cannot yet make itself, made by this model from a read (the maintainer,
// 2026-10-29: the chart's numbers are computed in Rust, board-window-2): the gate's room for the next build (dayroom.ts)
// and each day the week chart offers (dayview.ts). The steps where builds stop and the builds' line with the week from
// now are the window's own (board-window/src/chart.rs). Pure, no $.
import { roomOf, withNext } from './dayroom.ts'
import { dayOf, offered } from './dayview.ts'
import type { BoardData } from './model.ts'

export function chartOf(read: BoardData) {
  const room = roomOf(read)
  const u = withNext(read.usage!, room)
  const s = u.series!
  const days = offered(s).map((d) => dayOf(s, u, room, d.start))
  return { room, days }
}
