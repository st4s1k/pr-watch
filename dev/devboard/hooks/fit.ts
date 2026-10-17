// How many rows a list shows when it fills the room it has. Wide, Released fills the side column under Usage down to
// the bottom of the left column (the maintainer, 2026-10-09: "there's also some extra space here ... below usage,
// above bugs queue"). Pure, no $.
import { height, keyed, type Node } from './layout.ts'
import { LISTS, type ListKey, type Rows } from './lists.ts'

const CARD = 4                  // a card's lines besides its rows: its border's two, its title line and the line under it

// How many rows of `per` lines `room` lines hold, never fewer than `least`
export const fitRows = (room: number, per: number, least: number) => Math.max(least, Math.floor(room / per))

// Released's rows in the side column: as many releases as reach the bottom of `left`, under the cards `above` it
export const releasedRows = (left: Node, above: Node[]) =>
  fitRows(height(left) - above.reduce((h, n) => h + height(n), 0) - CARD, LISTS.released.lines || 1, LISTS.released.rows)

// The rows of the lists, read from their cards' rows as drawn (ui/List.tsx): what their scroll moves within. Fewer
// items than room show whole, so their count is as good as the room's. A list not drawn (the tools' fold shut) is left
// out
export function drawnRows(laid: Node): Rows {
  const out: Rows = {}
  for (const list of Object.keys(LISTS) as ListKey[]) {
    const rows = keyed(laid, list + '-rows')
    if (rows) out[list] = Math.ceil(height(rows) / (LISTS[list].lines || 1))
  }
  return out
}
