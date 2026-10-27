// The pane's state, in module variables: a reload (each save under --plugin-dir) resets them and session.start sets
// them again. Pure, no $: register.tsx and input.ts change it, then ask for a redraw.
import type { Chart } from './dayview.ts'
import type { BoardData, SuiteLog } from './model.ts'
import { partOf } from './dropdown.ts'
import { flip, folded, type Folded } from './folds.ts'
import type { Moving } from './ui/context.ts'
import type { Node } from './layout.ts'
import type { Note } from './toasts.ts'
import { clampTop, FIRST_PICKS, lengths, type ListKey, type Picks, type Previews, type Rows } from './lists.ts'
import { SEEN_FILES, type AppLane } from './reader/lanedone.ts'
import { SEEN } from './reader/toolsdone.ts'
import { statusLine } from './status.ts'

export const PANE = 'devboard'
export const SUITE = 'suitelog'                      // the suite log's own pane

export type Toggle = 'log' | 'watch' | 'watchBugs' | 'watchTests'   // what a button opens: the log (Sessions' Log), a Watch card

// What the board runs and writes, under board.tools (the tools' README, Layout)
export const paths = {
  queue: '/run-queue.sh',             // its tools too: errorwatch, follow, endsession (runner/ts/tools/)
  sessions: '/state/sessions.json',
  gate: '/state/gate.json',
  doneSeen: '/state/' + SEEN,         // the tools' Done: when Mark all seen was last pressed (reader/toolsdone.ts)
  laneSeen: (lane: AppLane) => '/state/' + SEEN_FILES[lane],   // an app lane's Done: the same (reader/lanedone.ts)
}

// What the board knows: the reader's last read, or why it failed
export const board = {
  tools: '',                          // the clone's dev/, set once the session is in a clone (places.ts)
  work: '',                           // PR_WATCH_WORK: where the work folders sit, when not beside the clone
  isOpen: false,
  named: false,                       // this session's name keeps the status line with the board closed (sessionname.ts)
  data: null as BoardData | null,
  problem: '',
  notes: [] as Note[],                // the notifications kept ($.state), as last read
  suite: null as SuiteLog | null,     // the suite log its pane shows, read when it opened (null while it is read)
  suiteTag: '',                       // the release it is of
  updated: null as { version: string; reads: number } | null,   // a newer version just loaded (version.ts): the fold says it
  changes: 0,                         // the presses that changed what the board shows (changedByPress): a read under way drops its result
}

// A press changed what the board shows (a Pause, Resume, Stop, Start, a setting, the gate, a clear): a read that began
// before it says the old state, so register.tsx's read drops what it read and reads once more (the maintainer,
// 2026-10-13: "when I press something, like resume, pause disappears, then reappears", and the gate's ▲▼ going back)
export function changedByPress() {
  board.changes += 1
}

// How it draws: /config's theme and reduced motion, the surface, and what moves at which frame
export const look = {
  theme: 'dark',
  reducedMotion: false,
  surface: '',
  frame: 0,
  moving: [] as Moving[],
  pulsing: false,                     // an In flight card's border pulses: tick draws the pane again
  pictures: false,                    // the terminal draws pictures (terminal.ts: Ghostty)
  blocks: false,                      // and block bars: Ghostty, also where Claude Code draws no pictures
}

// What the person did with it: what its buttons opened, the cards folded (kept across reloads: foldsio.ts), each list's
// first row, the list a click selected, the dropdown open, how many items each list card shows and the Usage card's
// chart (both kept across reloads: listsio.ts), where the pane scrolls
export const view = {
  toggles: { log: false, watch: false, watchBugs: false, watchTests: false } as Record<Toggle, boolean>,
  folds: {} as Folded,                // by card key, as a click on its title line left it (folds.ts)
  tops: { queue: 0, bugs: 0, testfix: 0, tools: 0, released: 0, done: 0, queueDone: 0, bugsDone: 0, testfixDone: 0,
    queueParked: 0, bugsParked: 0, testfixParked: 0, toolsParked: 0 } as Record<ListKey, number>,
  selected: null as ListKey | null,   // it takes the wheel and the arrow keys
  selectedAt: 0,                      // when: the focus move of that same click must not let it go again
  open: null as { id: string; value: string } | null,   // the dropdown whose list is open, and its pick then
  picks: { ...FIRST_PICKS } as Picks,
  previews: {} as Previews,           // each queue's pause here under the pointer (queuehit.tsx), as a row of its own
  asks: {} as Previews,               // each queue's item Build now asks about, once (queuehit.tsx, nowio.ts)
  hovers: {} as Previews,             // each queue's item whose title is under the pointer: drawn whole (queuehit.tsx)
  line: undefined as { card: string; line: string } | undefined,   // a card's cut line under the pointer: drawn whole (rowhit.tsx)
  chart: 'week' as Chart,             // the Usage card's: the week or the day
  day: null as number | null,         // and the day open then: its first hour in ms (none: today), kept across reloads (listsio.ts)
  dayHover: null as number | null,    // the day of the week chart under the pointer (dayhit.tsx)
  lastWheel: -Infinity,               // when the wheel last moved a list: a row at most every STEP_MS
  laid: null as Node | null,          // the board as last drawn, `laidCols` wide: where a wheel tick lands
  laidCols: 0,
  rows: {} as Rows,                   // the rows each list showed, as last drawn (fit.ts)
  paneOffset: 0,                      // the pane's scroll then
  bodyRows: 40,                       // its window: the arrow and page keys move the board by it
}

// The line under the prompt: why the last read failed, else the board in words. None (undefined clears it) where the
// board is closed, unless the session's name keeps it
export const statusText = () => (!board.isOpen && !board.named ? undefined
  : board.problem || (board.data ? statusLine(board.data) : ''))

// The card each button opens
const OPENS: Record<Toggle, string> = { log: 'log', watch: 'watch-card', watchBugs: 'watch-card-bugs', watchTests: 'watch-card-testfix' }

export function toggle(what: Toggle) {
  view.toggles[what] = !view.toggles[what]
  if (view.toggles[what] && folded(view.folds, OPENS[what])) fold(OPENS[what])   // Log and Watch open their card, never folded
}

// A click on a card's title line folds it, or opens it
export function fold(card: string) {
  view.folds = flip(view.folds, card)
}

// A click in a list selects it, one at a time; true when that changed what is drawn
export function select(key: ListKey, at: number) {
  view.selectedAt = at
  if (view.selected === key) return false
  view.selected = key
  return true
}

// A click on the board (a hit layer, the gate's box): an open dropdown shuts, and the click selects `list` or lets
// the selected one go (none); true when what is drawn changed
export function clicked(list: ListKey | null, at: number) {
  const shutNow = shut()
  return (list ? select(list, at) : letGo()) || shutNow
}

// A click elsewhere, Escape or a button lets the selected list go; true when one was selected
export function letGo() {
  if (!view.selected) return false
  view.selected = null
  return true
}

// A click on a dropdown's face (ui/Dropdown.tsx): its list opens, any other shuts, a selected list lets go; a click on
// the face of the one open shuts it
export function openDropdown(id: string, value: string) {
  view.selected = null
  view.open = view.open?.id === id ? null : { id, value }
}

// A pick, a click elsewhere, another button or Escape shuts the open dropdown; true when one was open
export function shut() {
  if (!view.open) return false
  view.open = null
  return true
}

// The focus ring moved onto `element` (none: one of the engine's own stops): the person moving it off the open
// dropdown's face and options (a click elsewhere, Tab or an arrow out of the list) shuts it; true when it did
export const ringMoved = (element: string | undefined, byPerson: boolean) =>
  !!view.open && byPerson && !partOf(view.open.id, element || '') && shut()

// A pane closes. The board's own ✕ or Escape (by the person) shuts an open dropdown first, then lets a selected list
// go: false, it stays open. Else the board closes: no 5 s reads, nothing open or selected when it opens again. (No
// Close button: Header.tsx)
export function closes(id: string, byPerson: boolean) {
  if (id !== PANE) return true
  if (byPerson && (shut() || letGo())) return false
  board.isOpen = false
  view.selected = null
  view.open = null
  return true
}

// A list card's dropdown picked how many items it shows
export function pickRows(list: ListKey, pick: string) {
  view.picks = { ...view.picks, [list]: pick }
}

// The Usage card's dropdown picked its chart: Day from it opens today
export function pickChart(pick: Chart) {
  view.chart = pick
  view.day = null
}

// A day picked on the week chart or by ‹ › (a day's first hour in ms): the Day view on it; none: back to the week
export function pickDay(ms: number | null) {
  view.chart = ms == null ? 'week' : 'day'
  view.day = ms
  view.dayHover = null
}

// Each list's length and window, as last drawn
export const shown = () => lengths(board.data, view.rows, view.previews)

// Moves a list `by` rows, within its ends
export function moveList(key: ListKey, by: number) {
  const { n, rows } = shown()[key]
  view.tops[key] = clampTop(clampTop(view.tops[key] || 0, n, rows) + by, n, rows)
}

// The wheel moved a list to its row `to` at `at`; true when that changed what is drawn
export function wheelTo(key: ListKey, to: number, at: number) {
  const { n, rows } = shown()[key]
  if (to === clampTop(view.tops[key] || 0, n, rows)) return false
  view.tops[key] = to
  view.lastWheel = at
  return true
}
