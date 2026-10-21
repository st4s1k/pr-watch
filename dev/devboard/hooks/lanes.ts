// The board's lanes: the runner's (build), the bug runner's (bugs) and the tools runner's (tools), each its In flight
// card over its queue (the maintainer, 2026-10-09: "reuse the views for the inflight and queue for build, bugs and
// tools"). A lane is one definition: its title, its stages (stages.ts), its reader of what its card says now, its edge,
// its Pause, its Watch and its queue. components/Lane.tsx draws any definition the same way ("the stages can be
// configurable for that common in flight component, template design pattern or something like that"): a new lane is a
// new entry here, no new component. Pure, no $.
import type { BoardData, Flight, Tone, ToolsFlight } from './model.ts'
import { pageLink, releaseLink } from './links.ts'
import type { QueueKey } from './lists.ts'
import { heldByYou, type PauseLane } from './reader/watchlanes.ts'
import { buildWait, gateSaid, lockSaid, NOTHING, toolsWait } from './runnerwait.ts'
import type { Toggle } from './state.ts'
import { pad, type Seg, type TextSeg } from './text.ts'
import { BUILD_STAGES, TOOLS_STAGES, type StageDef } from './stages.ts'
import { startWith } from './ui/segs.ts'
import { bugEdge, runnerEdge, toolsEdge, type FlightEdge } from './working.ts'

// A line a card says, keyed under the card's own short key ("why": "bf-why"); `end` said after it whole, the segs cut
// first
export type Said = { key: string; segs: Seg[]; end?: Seg[] }

// What a lane's card says now: its item in flight; its runner's state, beside its title (`word`, in `tone`); what it
// says before the item (why it stopped, how to start it); what it says with nothing in flight; what it says under
// either (the tools': what went live last); what follows the item's kind and cost (the tools': their stage, since
// when); a stage the watchdog unstuck; where its commit's link goes (PR Watch's lanes: pr-watch on GitHub; the tools
// have no GitHub)
export type LaneState = {
  flight: Flight | null; word?: string; tone?: Tone; notes?: Said[]; idle?: Said[]; foot?: Said[]; status?: TextSeg[]
  unstuck?: string; web?: string | null
  halted?: boolean                                // paused: its status says so, in place of the stage running
}

export type LaneDef = {
  title: string
  keys: { card: string; short: string; stage: string; journey: string }   // its card's, its lines' ("f-title"), its stages', its bar's
  stages: StageDef[]
  noun: string                                    // what comes after its item: "Next build", "Next bug"
  read: (d: BoardData) => LaneState | null        // null: not read yet
  edge: (d: BoardData) => FlightEdge
  pause: PauseLane                                // its own Pause (switches.ts)
  watch?: { toggle: Toggle; lane: '' | 'bugs' }   // what opens its Watch card, and whose sessions it shows; none: no Watch
  queue: { list: QueueKey; title: string; empty: string }
}

export const BUILD_LANE: LaneDef = {
  title: 'In flight', keys: { card: 'flight', short: 'f', stage: '', journey: 'journey' }, stages: BUILD_STAGES, noun: 'build',
  read: (d) => {
    const last = (d.releases || []).find((r) => !r.kind)   // PR Watch's own: the card's list has the boards' and tools' too
    const idle = [...buildWait(d), ...(last ? [{ key: 'last', segs: [{ t: 'Last release ', d: true }, { t: last.tag, b: true, href: releaseLink(d.web, last.tag) },
      { t: ' · ' + last.when, d: true }] }] : [])]
    return { flight: d.flight || null, idle, unstuck: d.runner.unstuck, web: d.web }
  },
  edge: runnerEdge, pause: 'queue', watch: { toggle: 'watch', lane: '' },
  queue: { list: 'queue', title: 'Queue', empty: 'The queue is empty.' },
}

const BUG_STATE: Record<string, [string, Tone?]> = {
  building: ['building'], shipping: ['shipping'], running: ['running'], waiting: ['waiting for a bug'],
  paused: ['waits for room', 'warning'], stopping: ['stops after this bug', 'warning'],
  stopped: ['stopped', 'error'], off: ['not running', 'warning'], restarting: ['restarts after this bug'],
}
// The bug runner's state in words, and its tone where it is not a calm one
export const bugState = (state: string) => {
  const [word, tone] = BUG_STATE[state] || [state]
  return { word, tone }
}

// The bug runner's: its state beside its title, "paused" while you hold it (its loop still runs: the maintainer,
// 2026-10-15, over "running" and "Paused by you": "so running or paused"); stopped, why, on what and how to start it
// again; with nothing in flight, what it waits for at the ship lock (runnerwait.ts)
function readBugs(d: BoardData): LaneState | null {
  const b = d.bugs
  if (!b) return null
  const r = b.runner
  const s = r.stopped || {}
  const stopped = r.state === 'stopped'
  const held = heldByYou(d, 'bugs') && !stopped && r.state !== 'off'
  const gate = r.state === 'paused' && r.paused && !held ? r.paused : null          // said as on the other cards
  const { word, tone } = held ? { word: 'paused', tone: 'warning' as Tone } : gate ? { word: '', tone: undefined } : bugState(r.state)
  const say = (key: string, name: string, segs: Seg[]): Said => ({ key, segs: [{ t: pad(name, 6), c: 'inactive' }, ...segs] })
  const notes = [
    ...(stopped && s.why ? [say('why', 'why', [{ t: s.why, c: 'error' }])] : []),
    ...(stopped && s.item ? [say('on', 'on', [{ t: s.item }])] : []),
    ...(stopped && s.said ? [say('said', 'said', [{ t: s.said, d: true }])] : []),
    ...(stopped || r.state === 'off' ? [{ key: 'start', segs: startWith(stopped ? 'Start it again' : 'Start it') }] : []),
    ...(gate ? gateSaid(gate) : []),
  ]
  const quiet = stopped || r.state === 'off' || (r.state === 'paused' && !!r.paused)   // its notes say it all
  const idle = quiet ? [] : r.waits ? lockSaid(r.waits)
    : r.state === 'waiting' ? [{ key: 'wait', segs: [{ t: 'No bug queued. It looks at main every 5 min.', d: true }] }] : [NOTHING]
  return { flight: b.flight || null, word: word + (stopped && s.time ? ' at ' + s.time : ''), tone, notes, idle, unstuck: r.unstuck,
    web: d.web }
}

export const BUGS_LANE: LaneDef = {
  title: 'Bugs in flight', keys: { card: 'bug-flight', short: 'bf', stage: 'bug-', journey: 'journey-bugs' }, stages: BUILD_STAGES,
  noun: 'bug', read: readBugs, edge: bugEdge, pause: 'bugs', watch: { toggle: 'watchBugs', lane: 'bugs' },
  queue: { list: 'bugs', title: 'Bugs', empty: 'No bugs queued.' },
}

// What the tools item in flight is doing, in a word
export const STAGE_WORDS: Record<string, string> = { build: 'building', check: 'checking', merge: 'waits to merge', live: 'waits to go live' }

// The tools' last item gone live today, like the build lane's last release, under its item or its idle line (the
// maintainer, 2026-10-12: "I don't see what was delivered by the dev tool runner"): "Last done <title> · 15:30"; it
// stays after Mark all as seen (`last`; an older read has only `done`)
function lastDone(d: BoardData): Said[] {
  const last = d.tools?.last ?? d.tools?.done?.[0]
  return last ? [{ key: 'last', segs: [{ t: 'Last done ', d: true }, { t: last.title, b: true }], end: [{ t: ' · ' + last.time, d: true }] }] : []
}

// "1 h 12 m" for 72, "9 min" under the hour
const spent = (min: number) => (min >= 60 ? Math.floor(min / 60) + ' h ' + (min % 60) + ' m' : min + ' min')

// The status line's start: the stage and since when; a failed check with a fix session on it says so, from the
// failure on ("Check failed 23:05 (tests) · a fix session fixes it · 1 h 12 m")
function toolsStatus(f: ToolsFlight): TextSeg[] {
  if (f.failed) {
    return [{ t: 'Check failed ' + f.failed.time + ' (' + f.failed.what + ')', c: 'warning', b: true },
      { t: ' · a fix session fixes it · ' + spent(f.failed.min), c: 'inactive' }]
  }
  return [{ t: STAGE_WORDS[f.stage] || f.stage, b: true }, ...(f.since ? [{ t: ' since ' + f.since, c: 'inactive' as const }] : [])]
}

// The tools': work.md's item (never the branch it is built on), who builds it, its stage since when; built in a cloud
// session, that session's page on ⌘Click (runner/ts/cloud.ts); nothing in flight, why their runner builds nothing
// (runnerwait.ts)
function readTools(d: BoardData): LaneState {
  const f = d.tools?.flight
  const foot = lastDone(d)
  if (!f) return { flight: null, word: 'work.md', idle: toolsWait(d), foot }
  return { flight: f, word: 'work.md, built ' + (f.by === 'hand' ? 'by hand' : 'by the tools runner'), foot,
    halted: f.built != null,
    status: f.built != null ? [{ t: 'paused · ' + f.built + ' min built', c: 'warning' as const, b: true }]   // the clock stops
      : [...toolsStatus(f),
      ...(pageLink(f.link) ? [{ t: '   ' }, { t: 'cloud session', c: 'permission' as const, href: pageLink(f.link) }] : [])] }
}

export const TOOLS_LANE: LaneDef = {
  title: 'In flight', keys: { card: 'tools-flight', short: 'tf', stage: 'tools-', journey: 'journey-tools' }, stages: TOOLS_STAGES,
  noun: 'tools item', read: readTools, edge: toolsEdge, pause: 'tools', queue: { list: 'tools', title: 'Queue', empty: "work.md's queue is empty." },
}

// The main column's lanes, top to bottom; the tools' is in the Dev tools fold (components/ToolsFold.tsx)
export const MAIN_LANES = [BUILD_LANE, BUGS_LANE]
