// The board's lanes: the runner's (build), the bug runner's (bugs), the tests runner's (lanes-tests.ts), the tools
// runner's (tools) and the Rust runner's (rust), each its In flight card over its queue, its Done and its Parked (the maintainer, 2026-10-09: "reuse the views for the inflight and queue for build, bugs and
// tools"). A lane is one definition: its title, its stages (stages.ts), its reader of what its card says now, its edge,
// its Pause, its Watch, its queue, its Done and its Parked. components/Lane.tsx draws any definition the same way ("the stages can be
// configurable for that common in flight component, template design pattern or something like that"): a new lane is a
// new entry here, no new component. Pure, no $.
import type { BoardData, Flight, Tone, ToolsFlight } from './model.ts'
import { pageLink, releaseLink } from './links.ts'
import type { DoneKey, ParkKey, QueueKey } from './lists.ts'
import type { DoneLane } from './reader/lanedone.ts'
import type { ParkLane } from './reader/lanepark.ts'
import type { PauseLane } from './reader/watchlanes.ts'
import { buildWait, toolsWait } from './runnerwait.ts'
import type { Toggle } from './state.ts'
import type { Seg, TextSeg } from './text.ts'
import { BUILD_STAGES, TOOLS_STAGES, type StageDef } from './stages.ts'
import { readWaiter } from './lanes-waiter.ts'
import { TESTS_LANE } from './lanes-tests.ts'
import { bugEdge, runnerEdge, rustEdge, toolsEdge, type FlightEdge } from './working.ts'

// A line a card says, keyed under the card's own short key ("why": "bf-why"); `end` said after it whole, the segs cut
// first
export type Said = { key: string; segs: Seg[]; end?: Seg[]; bar?: number }   // bar: a journey bar under it, this far along (0 to 1)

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
  watch?: { toggle: Toggle; lane: '' | 'bugs' | 'testfix' }   // what opens its Watch card, and whose sessions it shows; none: no Watch
  queue: { list: QueueKey; title: string; empty: string }
  done: { list: DoneKey; lane: DoneLane }         // its Done under its queue, and whose Mark all seen it presses
  parked: { list: ParkKey; lane: ParkLane }       // its Parked last, and the lane its Park and Unpark name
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
  queue: { list: 'queue', title: 'Queue', empty: 'The queue is empty.' }, done: { list: 'queueDone', lane: 'queue' },
  parked: { list: 'queueParked', lane: 'queue' },
}

export const BUGS_LANE: LaneDef = {
  title: 'In flight', keys: { card: 'bug-flight', short: 'bf', stage: 'bug-', journey: 'journey-bugs' }, stages: BUILD_STAGES,
  noun: 'bug', read: (d) => readWaiter(d, d.bugs, 'bugs', 'bug'), edge: bugEdge, pause: 'bugs', watch: { toggle: 'watchBugs', lane: 'bugs' },
  queue: { list: 'bugs', title: 'Queue', empty: 'No bugs queued.' }, done: { list: 'bugsDone', lane: 'bugs' },
  parked: { list: 'bugsParked', lane: 'bugs' },
}

// The Rust runner's lane (DECISIONS "PR Watch moves to Rust one piece at a time"): the bug runner's card, its queue dev/queue/rust/
export const RUST_LANE: LaneDef = {
  title: 'In flight', keys: { card: 'rust-flight', short: 'rf', stage: 'rust-', journey: 'journey-rust' }, stages: BUILD_STAGES,
  noun: 'Rust item', read: (d) => readWaiter(d, d.rust, 'rust', 'Rust item'), edge: rustEdge, pause: 'rust',
  queue: { list: 'rust', title: 'Queue', empty: 'dev/queue/rust/ is empty.' }, done: { list: 'rustDone', lane: 'rust' },
  parked: { list: 'rustParked', lane: 'rust' },
}

// What the tools item in flight is doing, in a word
export const STAGE_WORDS: Record<string, string> = { build: 'building', check: 'checking', merge: 'waits to merge', live: 'waits to go live' }

// The tools' last item gone live today, like the build lane's last release, under its item or its idle line (the
// maintainer, 2026-10-12: "I don't see what was delivered by the dev tool runner"): "Last done <title> · 15:30"; it
// stays after Mark all seen (`last`; an older read has only `done`)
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

// The tools': the queue folder's item (never the branch it is built on), who builds it, its stage since when; built in a cloud
// session, that session's page on ⌘Click (runner/ts/cloud.ts); nothing in flight, why their runner builds nothing
// (runnerwait.ts)
function readTools(d: BoardData): LaneState {
  const f = d.tools?.flight
  const foot = lastDone(d)
  if (!f) return { flight: null, word: 'dev/queue/tools', idle: toolsWait(d), foot }
  return { flight: f, word: 'dev/queue/tools, built ' + (f.by === 'hand' ? 'by hand' : 'by the tools runner'), foot,
    halted: f.built != null,
    status: f.built != null ? [{ t: 'paused · ' + f.built + ' min built', c: 'warning' as const, b: true }]   // the clock stops
      : [...toolsStatus(f),
      ...(pageLink(f.link) ? [{ t: '   ' }, { t: 'cloud session', c: 'permission' as const, href: pageLink(f.link) }] : [])] }
}

export const TOOLS_LANE: LaneDef = {
  title: 'In flight', keys: { card: 'tools-flight', short: 'tf', stage: 'tools-', journey: 'journey-tools' }, stages: TOOLS_STAGES,
  noun: 'tools item', read: readTools, edge: toolsEdge, pause: 'tools', queue: { list: 'tools', title: 'Queue', empty: "dev/queue/tools/ is empty." },
  done: { list: 'done', lane: 'tools' }, parked: { list: 'toolsParked', lane: 'tools' },
}

export { bugState } from './lanes-waiter.ts'

// The board's lanes, top to bottom, each under its heading (lanegroups.ts)
export const LANES = [BUILD_LANE, BUGS_LANE, TESTS_LANE, TOOLS_LANE, RUST_LANE]
