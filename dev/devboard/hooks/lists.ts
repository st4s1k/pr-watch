// The lists that scroll (each lane's Queue, Done and Parked, Released), each drawn by the one list card (ui/List.tsx):
// their items, how many show at once, their ▲ ▼ buttons, their dropdown's picks. Pure, no $.
import { bugsWait } from './bugswait.ts'
import { cuts, type Cuts } from './forecast.ts'
import type { BoardData, QueueItem, Release, ToolsDone } from './model.ts'
import type { ParkedRow } from './reader/lanepark.ts'
import { laneBy, RUNNERS } from './reader/lanetable.ts'
import { agyRuns, inEffect, onAgy, shown, type Lane } from './settings.ts'
import { heldByYou } from './reader/watchlanes.ts'

export type DoneKey = 'queueDone' | 'bugsDone' | 'testfixDone' | 'rustDone' | 'done'   // each lane's Done; 'done' the tools'
export type ParkKey = 'queueParked' | 'bugsParked' | 'testfixParked' | 'rustParked' | 'toolsParked'   // each lane's Parked
export type ListKey = 'queue' | 'bugs' | 'testfix' | 'tools' | 'rust' | 'released' | DoneKey | ParkKey
export type QueueKey = Exclude<ListKey, 'released' | DoneKey | ParkKey>
export const isQueue = (key: ListKey): key is QueueKey => (QUEUES as string[]).includes(key)
export const isParked = (key: ListKey): key is ParkKey => (PARKS as string[]).includes(key)
export const isDone = (key: ListKey): key is DoneKey => (DONES as string[]).includes(key)
// `lines`: an item's lines on the card, when more than one (Released: its tag, then its titles)
type List<T> = { items: (d: BoardData | null) => T[]; rows: number; up: string; down: string; lines?: number }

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

export const LISTS: { queue: List<QueueItem>; bugs: List<QueueItem>; testfix: List<QueueItem>; tools: List<QueueItem>; rust: List<QueueItem>;
  released: List<Release>; done: List<ToolsDone>; queueDone: List<ToolsDone>; bugsDone: List<ToolsDone>; testfixDone: List<ToolsDone>
  rustDone: List<ToolsDone>; queueParked: List<ParkedRow>; bugsParked: List<ParkedRow>; testfixParked: List<ParkedRow>
  rustParked: List<ParkedRow>; toolsParked: List<ParkedRow> } = {
  queue: { items: (d) => d?.queue?.next || [], rows: QUEUE_ROWS, up: 'q-up', down: 'q-down' },
  bugs: { items: (d) => d?.bugs?.queue?.next || [], rows: QUEUE_ROWS, up: 'b-up', down: 'b-down' },
  testfix: { items: (d) => d?.testfix?.queue?.next || [], rows: QUEUE_ROWS, up: 'ts-up', down: 'ts-down' },   // the tests runner's
  tools: { items: (d) => d?.tools?.queue?.next || [], rows: QUEUE_ROWS, up: 't-up', down: 't-down' },
  rust: { items: (d) => d?.rust?.queue?.next || [], rows: QUEUE_ROWS, up: 'rs-up', down: 'rs-down' },   // the Rust runner's
  released: { items: (d) => d?.releases || [], rows: 3, up: 'r-up', down: 'r-down', lines: 2 },   // three, until more are picked
  done: { items: (d) => d?.tools?.done || [], rows: QUEUE_ROWS, up: 'dn-up', down: 'dn-down' },   // the tools' items gone live since Mark all seen
  queueDone: { items: (d) => d?.done?.queue || [], rows: QUEUE_ROWS, up: 'qd-up', down: 'qd-down' },   // each app lane's (reader/lanedone.ts)
  bugsDone: { items: (d) => d?.done?.bugs || [], rows: QUEUE_ROWS, up: 'bd-up', down: 'bd-down' },
  testfixDone: { items: (d) => d?.done?.testfix || [], rows: QUEUE_ROWS, up: 'tsd-up', down: 'tsd-down' },
  rustDone: { items: (d) => d?.done?.rust || [], rows: QUEUE_ROWS, up: 'rsd-up', down: 'rsd-down' },
  queueParked: { items: (d) => d?.parked?.queue || [], rows: QUEUE_ROWS, up: 'qp-up', down: 'qp-down' },   // each lane's (reader/lanepark.ts)
  bugsParked: { items: (d) => d?.parked?.bugs || [], rows: QUEUE_ROWS, up: 'bp-up', down: 'bp-down' },
  testfixParked: { items: (d) => d?.parked?.testfix || [], rows: QUEUE_ROWS, up: 'tsp-up', down: 'tsp-down' },
  rustParked: { items: (d) => d?.parked?.rust || [], rows: QUEUE_ROWS, up: 'rsp-up', down: 'rsp-down' },
  toolsParked: { items: (d) => d?.parked?.tools || [], rows: QUEUE_ROWS, up: 'tp-up', down: 'tp-down' },
}
export const isList = (key: string): key is ListKey => Object.hasOwn(LISTS, key)

// The list a hit layer is of: its rows' layer is keyed by the list, the words of its title line by the list and
// "-title" (EdgeCard, ui/layers.tsx), the one under its card by the list and "-edge" (ui/layers.tsx); null for any other layer
export function listOf(layer: string): ListKey | null {
  const key = layer.replace(/-(title|edge)$/, '')
  return isList(key) ? key : null
}

// How many items each list card shows, picked from the dropdown in its title line (the maintainer, 2026-10-09: "also
// want a dropdown selection of how many items per queue I see for regular build and bug build, but the tool build
// queue should occupy dev tools height + the same selector"): 4, 6, 8, 10 or all, the tools' queue too (no "fit" since
// it sits under its In flight: "get rid of the fit option, make it as any other queue"). Released and the tools' Done
// the same (the maintainer, 2026-10-12: "yes", to one list parent for all five lists); Released's first pick is its
// own, FILL: as many as fill its room (fit.ts), until one is picked. Kept across reloads (listsio.ts); a kept pick no
// longer offered goes back to the first
export type Picks = Record<ListKey, string>
export const ALL = 'all'
export const FILL = ''
export const FIRST_PICKS: Picks = { queue: '4', bugs: '4', testfix: '4', tools: '4', rust: '4', released: FILL, done: '4', queueDone: '4',
  bugsDone: '4', testfixDone: '4', rustDone: '4', queueParked: '4', bugsParked: '4', testfixParked: '4', rustParked: '4', toolsParked: '4' }
export const QUEUES = RUNNERS.map((r) => r.state) as QueueKey[]   // the runners with a queue card (lanetable.ts)
const DONES: DoneKey[] = ['queueDone', 'bugsDone', 'testfixDone', 'rustDone', 'done']
const PARKS: ParkKey[] = ['queueParked', 'bugsParked', 'testfixParked', 'rustParked', 'toolsParked']
export const CHOICES = ['4', '6', '8', '10', ALL]

// The rows a pick shows of `n` items; a pick that is none of the choices (Released's FILL) shows `fill`
export function rowsFor(pick: string, n: number, fill = QUEUE_ROWS) {
  if (pick === ALL) return n
  const rows = CHOICES.includes(pick) ? Number.parseInt(pick, 10) : 0
  return rows > 0 ? rows : fill
}

// The picks kept, each one a list card has among its choices; the first picks for the rest
export function picksOf(kept: unknown): Picks {
  const k = (kept && typeof kept === 'object' ? kept : {}) as Record<string, unknown>
  const one = (list: ListKey) => (typeof k[list] === 'string' && CHOICES.includes(k[list] as string) ? k[list] as string : FIRST_PICKS[list])
  return Object.fromEntries((Object.keys(LISTS) as ListKey[]).map((list) => [list, one(list)])) as Picks
}

// The rows a list showed as the board last drew it (fit.ts); a list not drawn shows its LISTS rows
export type Rows = Partial<Record<ListKey, number>>

// Where in queue <key> the item titled <title> is: -1 when none
const plain = (t: string) => t.replace(/\s+/g, ' ').trim().replace(/\.$/, '')
const placeOf = (d: BoardData | null, key: QueueKey, title?: string) =>
  (title ? LISTS[key].items(d).findIndex((i) => plain(i.title) === plain(title)) : -1)

// The runner of queue <key>: the feature runner's block sits at the top of the data, the others' in their own
export const runnerOf = (d: BoardData | null | undefined, key: QueueKey) => (key === 'queue' ? d?.runner : d?.[key]?.runner)

// The runner's key in the settings of queue <key>
const lane = (key: QueueKey) => laneBy('state', key)!.env as Lane

// Each queue's items its runner takes in turn: none for a runner stopped, off, paused by you or on Antigravity (it spends
// none of the week), and none from its pause here on (the maintainer, 2026-10-14: "manual pauses should affect that
// estimate"): the other queues get the room
export function turnLists(d: BoardData | null, now = new Date()): Record<QueueKey, QueueItem[]> {
  const takes = (k: QueueKey) => !!d && !!runnerOf(d, k)?.running && !heldByYou(d, k) && !onAgy(d, lane(k), now)
  const upTo = (k: QueueKey) => {
    const at = placeOf(d, k, d?.pause_at?.[k])
    return at < 0 ? LISTS[k].items(d) : LISTS[k].items(d).slice(0, at)
  }
  return Object.fromEntries(QUEUES.map((k) => [k, takes(k) ? upTo(k) : []])) as Record<QueueKey, QueueItem[]>
}

// The lines over the items the 5-hour window or the week will not reach, in each queue (forecast.ts); a runner stopped,
// off, paused by you or on Antigravity takes no turn, and its list gets no line (the maintainer, 2026-10-12: "if I turn on
// two runners, there should be more faded in one runner")
export const queueCuts = (d: BoardData | null, previews: Previews = {}, now = new Date()): Cuts =>
  underVips(withPauses(withHeld(onSubscription(cuts(turnLists(d, now), d?.usage), d, now), d), d, previews), d)

// VIP items (reader/vip.ts) build past the gate, the window and the week: the lines that stood over or among them stand just
// under the last one (the maintainer, 2026-10-27: "above the builds pause here line")
function underVips(all: Cuts, d: BoardData | null): Cuts {
  for (const key of QUEUES) {
    const last = LISTS[key].items(d).findLastIndex((i) => i.vip)
    if (last >= 0 && all[key]) all[key] = all[key].map((c) => (c.at <= last && !c.pause && !c.preview ? { ...c, at: last + 1 } : c)).sort((a, b) => a.at - b.at)   // the list draws them in order
  }
  return all
}

// The week's and the window's lines belong to the subscription: a runner on the API credit or the cloud is not held by
// them (the maintainer, 2026-10-25: "don't show these on non subscription modes"); its pause lines stay
function onSubscription(all: Cuts, d: BoardData | null, now: Date): Cuts {
  const s = shown(d)
  for (const key of QUEUES) {
    if (inEffect(s[lane(key)].source, !!d?.api_credit, !!d?.cloud_on, agyRuns(d, now)) !== 'subscription') all[key] = all[key].filter((c) => c.gate)
  }
  return all
}

// A runner the usage gate holds now stands before its first item: its pause line sits over item 1 and says when the
// gate's note gave room, in place of a line further down worked out from the week. The maintainer, 2026-10-20: "builds
// pause here · go on ≈ Tue 13:40" under item 3 while the feature runner was held before item 1 (room about 12:43)
export function withHeld(all: Cuts, d: BoardData | null): Cuts {
  for (const key of QUEUES) {
    const runner = runnerOf(d, key)
    const held = runner?.paused
    const bugs = held || key !== 'queue' ? 0 : d?.runner.bugs_wait ?? 0                      // the Bugs-first rule holds the feature runner
    if (!d || !(held || bugs) || !runner?.running || heldByYou(d, key) || !LISTS[key].items(d).length) continue
    const words = held ? 'builds pause here' + (held.until ? ' · go on ≈ ' + held.until : '') : bugsWait(bugs)
    all[key] = [{ at: 0, words, faint: 'week', gate: true }, ...all[key].filter((c) => !c.gate && c.at > 0)]
  }
  return all
}

// Each queue's "pause here" under the pointer (queuehit.tsx): the title of the item it would stand before; a hover: the
// title of the row under the pointer, on a queue or a Parked part
export type Previews = Partial<Record<ListKey, string>>

// Each queue's "pause here" (the board's ‖, d.pause_at) as one more line, right before the item it names, the items
// under it faded: its runner builds none of them until Resume. The one under the pointer (<previews>) too, as a row of
// its own that fades nothing (the maintainer, 2026-10-14: "insert the preview as a new row in the queue"); before the
// item a pause stands before already, the pointer is on that pause's ‖: it says what a click does
function withPauses(all: Cuts, d: BoardData | null, previews: Previews): Cuts {
  for (const key of QUEUES) {
    const at = placeOf(d, key, d?.pause_at?.[key])
    const before = placeOf(d, key, previews[key])
    if (!all[key]) continue
    const undo = before >= 0 && before === at ? { undo: true as const } : {}   // the pointer on its ‖
    if (at >= 0) all[key] = [...all[key], { at, words: 'paused here by you', faint: 'window' as const, pause: true as const, ...undo }]
    if (before >= 0 && before !== at) all[key] = [...all[key], { at: before, words: 'pause here', faint: 'window' as const, preview: true as const }]
    all[key] = all[key].sort((a, b) => a.at - b.at)                   // a line before the same item keeps its order
  }
  return all
}

// Each list's length and window: what the wheel and the keys move within (a queue's lines are rows of it)
export type Lengths = Record<ListKey, { n: number; rows: number }>
export function lengths(d: BoardData | null, drawn: Rows = {}, previews: Previews = {}): Lengths {
  const lines = queueCuts(d, previews)
  return Object.fromEntries((Object.keys(LISTS) as ListKey[]).map((k) => [k,
    { n: LISTS[k].items(d).length + (k in lines ? lines[k as QueueKey].length : 0), rows: drawn[k] ?? LISTS[k].rows }])) as Lengths
}
