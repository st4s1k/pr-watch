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
  released: { items: (d) => d?.releases || [], rows: 3, up: 'r-up', down: 'r-down' },   // the least: wide, it fills its room (fit.ts)
}
export const isList = (key: string): key is ListKey => Object.hasOwn(LISTS, key)

// The rows a list showed as the board last drew it, where it fills its room (fit.ts); the others show their LISTS rows
export type Rows = Partial<Record<ListKey, number>>

// Each list's length and window: what the wheel and the keys move within
export type Lengths = Record<ListKey, { n: number; rows: number }>
export const lengths = (d: BoardData | null, drawn: Rows = {}): Lengths => Object.fromEntries((Object.keys(LISTS) as ListKey[])
  .map((k) => [k, { n: LISTS[k].items(d).length, rows: drawn[k] ?? LISTS[k].rows }])) as Lengths
