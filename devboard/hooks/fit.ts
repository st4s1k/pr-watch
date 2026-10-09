// How many rows a list shows when it fills the room it has. Wide, Released fills the side column under Usage down to
// the bottom of the left column (the maintainer, 2026-10-09: "there's also some extra space here ... below usage,
// above bugs queue"). Pure, no $.
import { height, keyed, type Node } from './layout.ts'
import { LISTS, type Rows } from './lists.ts'

const CARD = 3                  // a card's lines besides its rows: its border's two and its title line
const RELEASE = 2               // a release's lines: its tag, then its titles

// How many rows of `per` lines `room` lines hold, never fewer than `least`
export const fitRows = (room: number, per: number, least: number) => Math.max(least, Math.floor(room / per))

// Released's rows in the side column: as many releases as reach the bottom of `left`, under the cards `above` it
export const releasedRows = (left: Node, above: Node[]) =>
  fitRows(height(left) - above.reduce((h, n) => h + height(n), 0) - CARD, RELEASE, LISTS.released.rows)

// The rows of the lists that fill their room, read from their cards as drawn: what their scroll moves within. Fewer
// releases than room show whole, so their count is as good as the room's
export function drawnRows(laid: Node): Rows {
  const released = keyed(laid, 'released')
  return released ? { released: fitRows(height(released) - CARD, RELEASE, LISTS.released.rows) } : {}
}
