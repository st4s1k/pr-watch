// How many rows a list shows when it fills the room it has. Wide, Released fills the side column under Usage down to
// the bottom of the left column (the maintainer, 2026-10-09: "there's also some extra space here ... below usage,
// above bugs queue"); the tools' queue, at "fit", is as tall as its In flight card beside it ("the tool build queue
// should occupy dev tools height"). Pure, no $.
import { height, keyed, type Node } from './layout.ts'
import { LISTS, QUEUE_ROWS, QUEUES, type Rows } from './lists.ts'

const CARD = 3                  // a card's lines besides its rows: its border's two and its title line
const RELEASE = 2               // a release's lines: its tag, then its titles

// How many rows of `per` lines `room` lines hold, never fewer than `least`
export const fitRows = (room: number, per: number, least: number) => Math.max(least, Math.floor(room / per))

// Released's rows in the side column: as many releases as reach the bottom of `left`, under the cards `above` it
export const releasedRows = (left: Node, above: Node[]) =>
  fitRows(height(left) - above.reduce((h, n) => h + height(n), 0) - CARD, RELEASE, LISTS.released.rows)

// The tools' queue at "fit", beside its In flight card `flight`: as many rows as the card is tall, less its title
// line, never fewer than QUEUE_ROWS (nothing in flight, one line: QUEUE_ROWS)
export const besideRows = (flight: Node) => fitRows(height(flight) - CARD, 1, QUEUE_ROWS)

// The rows of the lists, read from their cards as drawn: what their scroll moves within. Fewer items than room show
// whole, so their count is as good as the room's. A list not drawn (the tools' fold shut) is left out
export function drawnRows(laid: Node): Rows {
  const out: Rows = {}
  const released = keyed(laid, 'released')
  if (released) out.released = fitRows(height(released) - CARD, RELEASE, LISTS.released.rows)
  for (const list of QUEUES) {
    const rows = keyed(laid, list + '-rows')
    if (rows) out[list] = height(rows)
  }
  return out
}
