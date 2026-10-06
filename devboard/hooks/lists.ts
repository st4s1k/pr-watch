// The lists that scroll (Queue, Bugs, Tools, Released): their items, how many show at once, their ▲ ▼ buttons. Pure, no
// $.
import type { BoardData, QueueItem, Release } from './model.ts'

export type ListKey = 'queue' | 'bugs' | 'tools' | 'released'
type List<T> = { items: (d: BoardData | null) => T[]; rows: number; up: string; down: string }

export const QUEUE_ROWS = 4                       // a queue shows this many items; the rest scroll into them
export const clampTop = (top: number, n: number, rows = QUEUE_ROWS) => Math.max(0, Math.min(top, n - rows))

export const LISTS: { queue: List<QueueItem>; bugs: List<QueueItem>; tools: List<QueueItem>; released: List<Release> } = {
  queue: { items: (d) => d?.queue?.next || [], rows: QUEUE_ROWS, up: 'q-up', down: 'q-down' },
  bugs: { items: (d) => d?.bugs?.queue?.next || [], rows: QUEUE_ROWS, up: 'b-up', down: 'b-down' },
  tools: { items: (d) => d?.tools?.queue?.next || [], rows: QUEUE_ROWS, up: 't-up', down: 't-down' },
  released: { items: (d) => d?.releases || [], rows: 3, up: 'r-up', down: 'r-down' },
}
export const isList = (key: string): key is ListKey => Object.hasOwn(LISTS, key)

// Each list's length and window: what the wheel and the keys move within
export type Lengths = Record<ListKey, { n: number; rows: number }>
export const lengths = (d: BoardData | null): Lengths => ({
  queue: { n: LISTS.queue.items(d).length, rows: LISTS.queue.rows },
  bugs: { n: LISTS.bugs.items(d).length, rows: LISTS.bugs.rows },
  tools: { n: LISTS.tools.items(d).length, rows: LISTS.tools.rows },
  released: { n: LISTS.released.items(d).length, rows: LISTS.released.rows },
})
