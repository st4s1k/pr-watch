// The NOW card's rows (components/Now.tsx): the runner, the bug runner, the tests runner and the tools runner, each its dot, its name,
// its state and its own use of the week, then the others' use; a runner the board does not show has no row. Laid in
// columns, one row a line (the maintainer, 2026-10-13: "can the runners be stacked vertically? so that their
// indicators line up, easier to make a quick visual evaluation"): the names padded to the longest, the states in one
// column, the shares right-aligned in the last ("< 1 %" lines up on its "%"); no share read yet, no last column. Where
// a line is too narrow, the state is cut with …, never the name, the share or the room kept for its buttons (Now.tsx).
// Pure, no $.
import { byYou as youStopped, byYouWords, finished } from './finished.ts'
import type { BoardData, CloneWait, Shares, Stopped, Tone } from './model.ts'
import { heldByYou, type PauseLane } from './reader/watchlanes.ts'
import { cut, pad, padStart, width, type TextSeg } from './text.ts'
import { toolsState } from './toolsrunner.ts'
import { bugState } from './lanes.ts'
import { bugsWait } from './bugswait.ts'
import { weekShare } from './weekshare.ts'

// A runner's state: its word, and its dot's tone (green when none)
export type RowState = { word: string; tone?: Tone }
// A row: its key, its dot (none for the others), its name, its state, its share ("" when none) and its runner's lane,
// for its Pause and Session (none for the others)
export type RunnerRow = { key: string; name: string; dot?: Tone; word: string; share: string; lane?: PauseLane }

const BY_YOU: RowState = { word: 'paused by you', tone: 'warning' }
const DOWN = ['stopped', 'off']   // a runner that stopped or is not running says so, paused or not
const GAP = '  '                  // between two columns

// Paused by you: by the RUNNERS card's Pause (state/PAUSED) or its In flight card's (state/PAUSED-<lane>). The
// maintainer, 2026-10-10, on the row saying "running" while two runners were paused: "maybe here should be displayed as
// paused"
// A runner that holds for a ticket session's wait for the Mac (the maintainer, 2026-10-21: "the dev runners yield"):
// "holds: API-4817 waits for the Mac"
const holding = (holds: string | undefined, s: RowState, down: boolean): RowState =>
  (!down && holds ? { word: 'holds: ' + holds, tone: 'warning' } : s)
const byYou = (d: BoardData, lane: PauseLane, s: RowState, down: boolean, holds?: string): RowState =>
  (!down && heldByYou(d, lane) ? BY_YOU : holding(holds, s, down))

// A runner you stopped (its loop ended on its STOP file): amber, "stopped by you at 20:54"
const stoppedByYou = (stopped: Stopped | null | undefined, s: RowState): RowState =>
  (youStopped(stopped) ? { word: byYouWords(stopped), tone: 'warning' } : s)

// The runner (main): stopped, restarts, paused by the gate, stopping or running
function runner(d: BoardData): RowState {
  const r = d.runner
  const s: RowState = !r.running ? (d.stop ? { word: 'stopped by you', tone: 'warning' }
      : finished(r.stopped) ? { word: 'done', tone: 'inactive' } : { word: 'stopped', tone: 'error' })
    : r.restarting ? { word: 'restarts after this item', tone: 'inactive' }
    : r.paused ? { word: 'paused', tone: 'warning' }
    : r.bugs_wait ? { word: bugsWait(r.bugs_wait), tone: 'warning' }
    : r.stopping ? { word: 'stopping', tone: 'warning' } : { word: 'running' }
  return byYou(d, 'queue', stoppedByYou(r.stopped, s), !r.running, r.holds)
}

// A runner's own use of the week, in % (weekshare.ts): "" until it is read
const share = (d: BoardData, lane: keyof Shares) => (d.shares && weekShare(d.shares[lane], d.usage)) || ''

const row = (key: string, name: string, lane: PauseLane, s: RowState, used: string): RunnerRow =>
  ({ key, name, dot: s.tone || 'success', word: s.word, share: used, lane })

// The rows the board shows, in order: the runner, the bug runner, the tests runner, the tools runner, the others
export function runnerRows(d: BoardData): RunnerRow[] {
  const b = d.bugs?.runner
  const t = d.testfix?.runner
  const tr = d.tools?.runner
  const others = share(d, 'others')
  return [row('runner', 'runner', 'queue', runner(d), share(d, 'runner')),
    ...(b ? [row('bugs', 'bug runner', 'bugs', byYou(d, 'bugs', stoppedByYou(b.stopped, bugState(b.state)), DOWN.includes(b.state), b.holds), share(d, 'bugs'))] : []),
    ...(t ? [row('testfix', 'tests runner', 'testfix', byYou(d, 'testfix', stoppedByYou(t.stopped, bugState(t.state, 'test')), DOWN.includes(t.state), t.holds), share(d, 'testfix'))] : []),
    ...(tr ? [row('tools', 'tools runner', 'tools', byYou(d, 'tools', stoppedByYou(tr.stopped, toolsState(tr.state)), DOWN.includes(tr.state), tr.holds), share(d, 'tools'))] : []),
    ...(others ? [{ key: 'others', name: 'others', word: '', share: others }] : [])]
}

const widest = (words: string[]) => Math.max(0, ...words.map((w) => width(w)))

// The rows in columns on lines of `w`, `kept` columns of each left for its buttons: each line its dot (two blanks for
// none), its name, its state, its share
export function rowLines(rows: RunnerRow[], w: number, kept = 0): { key: string; segs: TextSeg[] }[] {
  const names = widest(rows.map((r) => r.name))
  const shares = widest(rows.map((r) => r.share))
  const last = shares ? GAP.length + shares : 0
  const states = Math.max(1, Math.min(widest(rows.map((r) => r.word)), w - kept - 2 - names - GAP.length - last))
  return rows.map((r) => ({ key: r.key, segs: [
    r.dot ? { t: '●', c: r.dot } : { t: ' ' }, { t: ' ' + pad(r.name, names) + GAP, c: 'inactive' },
    { t: shares ? pad(cut(r.word, states), states) : cut(r.word, states), c: 'inactive' },
    ...(shares ? [{ t: GAP + padStart(r.share, shares), c: 'inactive' as const }] : [])] }))
}

// The watchdog's line: on or off, the doctors it started in the last 12 h
export const watchdogLine = (d: BoardData): TextSeg[] => [{ t: '●', c: d.watchdog.running ? 'success' : 'warning' },
  { t: ' watchdog ' + (d.watchdog.running ? 'on' : 'off') + ' · doctors ' + d.watchdog.doctors + ' of ' + d.watchdog.doctors_max + ' in 12 h', c: 'inactive' }]

// The clone's wait, in amber under the rows: why, how far behind main, since when (the dev checkout fell 111 commits behind
// unseen, 2026-10-22)
export const cloneWaitLine = (w: CloneWait) =>
  `Clone waits: ${w.why} · ${w.behind} behind${w.since ? ` · since ${w.since}` : ''}`
