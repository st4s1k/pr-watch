// The lists that scroll (Queue, Bugs, Tools, Released, the tools' Done): their items, how many show at once, their ▲ ▼
// buttons. Pure, no $.
import { cuts, type Cuts } from './forecast.ts'
import type { BoardData, QueueItem, Release, ToolsDone } from './model.ts'
import { heldByYou } from './reader/watchlanes.ts'

export type ListKey = 'queue' | 'bugs' | 'tools' | 'released' | 'done'
export type QueueKey = Exclude<ListKey, 'released' | 'done'>
type List<T> = { items: (d: BoardData | null) => T[]; rows: number; up: string; down: string }

export const QUEUE_ROWS = 4                       // a queue shows this many items unless picked otherwise; the rest scroll into them
export const clampTop = (top: number, n: number, rows = QUEUE_ROWS) => Math.max(0, Math.min(top, n - rows))

// What a list shows of `all`: `rows` from `top`, kept within its ends; whether it holds more, and then where it is
// ("1–4 of 6")
export function page<T>(all: T[], top: number, rows: number) {
  const from = clampTop(top, all.length, rows)
  const shown = all.slice(from, from + rows)
  const scrolls = all.length > rows
  return { from, shown, scrolls, range: scrolls ? (from + 1) + '–' + (from + shown.length) + ' of ' + all.length : '' }
}

export const LISTS: { queue: List<QueueItem>; bugs: List<QueueItem>; tools: List<QueueItem>; released: List<Release>; done: List<ToolsDone> } = {
  queue: { items: (d) => d?.queue?.next || [], rows: QUEUE_ROWS, up: 'q-up', down: 'q-down' },
  bugs: { items: (d) => d?.bugs?.queue?.next || [], rows: QUEUE_ROWS, up: 'b-up', down: 'b-down' },
  tools: { items: (d) => d?.tools?.queue?.next || [], rows: QUEUE_ROWS, up: 't-up', down: 't-down' },
  released: { items: (d) => d?.releases || [], rows: 3, up: 'r-up', down: 'r-down' },   // the least: wide, it fills its room (fit.ts)
  done: { items: (d) => d?.tools?.done || [], rows: QUEUE_ROWS, up: 'dn-up', down: 'dn-down' },   // the tools' items gone live today
}
export const isList = (key: string): key is ListKey => Object.hasOwn(LISTS, key)

// The list a hit layer is of: its rows' layer is keyed by the list, the words of its title line by the list and
// "-title" (QueueList.tsx), the one under its card by the list and "-edge" (ui/layers.tsx); null for any other layer
export function listOf(layer: string): ListKey | null {
  const key = layer.replace(/-(title|edge)$/, '')
  return isList(key) ? key : null
}

// How many items each queue card shows, picked from the dropdown in its title line (the maintainer, 2026-10-09: "also
// want a dropdown selection of how many items per queue I see for regular build and bug build, but the tool build
// queue should occupy dev tools height + the same selector"): 4, 6, 8, 10 or all, the tools' queue too (no "fit" since
// it sits under its In flight: "get rid of the fit option, make it as any other queue"). Kept across reloads
// (listsio.ts); a kept pick no longer offered goes back to 4
export type Picks = Record<QueueKey, string>
export const ALL = 'all'
export const FIRST_PICKS: Picks = { queue: '4', bugs: '4', tools: '4' }
export const QUEUES = Object.keys(FIRST_PICKS) as QueueKey[]
export const CHOICES = ['4', '6', '8', '10', ALL]

// The rows a pick shows of `n` items
export function rowsFor(pick: string, n: number) {
  if (pick === ALL) return n
  const rows = Number.parseInt(pick, 10)
  return rows > 0 ? rows : QUEUE_ROWS
}

// The picks kept, each one a queue card has among its choices; the first picks for the rest
export function picksOf(kept: unknown): Picks {
  const k = (kept && typeof kept === 'object' ? kept : {}) as Record<string, unknown>
  const one = (list: QueueKey) => (typeof k[list] === 'string' && CHOICES.includes(k[list] as string) ? k[list] as string : FIRST_PICKS[list])
  return Object.fromEntries(QUEUES.map((list) => [list, one(list)])) as Picks
}

// The rows a list showed as the board last drew it (fit.ts); a list not drawn shows its LISTS rows
export type Rows = Partial<Record<ListKey, number>>

// The lines over the items the 5-hour window or the week will not reach, in each queue (forecast.ts); a runner stopped,
// off or paused by you takes no turn, and its list gets no line (the maintainer, 2026-10-12: "if I turn on two
// runners, there should be more faded in one runner")
export function queueCuts(d: BoardData | null): Cuts {
  const running = { queue: d?.runner?.running, bugs: d?.bugs?.runner?.running, tools: d?.tools?.runner?.running }
  const takes = (k: QueueKey) => !!d && !!running[k] && !heldByYou(d, k)
  return cuts(Object.fromEntries(QUEUES.map((k) => [k, takes(k) ? LISTS[k].items(d) : []])) as Record<QueueKey, QueueItem[]>, d?.usage)
}

// Each list's length and window: what the wheel and the keys move within (a queue's lines are rows of it)
export type Lengths = Record<ListKey, { n: number; rows: number }>
export function lengths(d: BoardData | null, drawn: Rows = {}): Lengths {
  const lines = queueCuts(d)
  return Object.fromEntries((Object.keys(LISTS) as ListKey[]).map((k) => [k,
    { n: LISTS[k].items(d).length + (k in lines ? lines[k as QueueKey].length : 0), rows: drawn[k] ?? LISTS[k].rows }])) as Lengths
}
