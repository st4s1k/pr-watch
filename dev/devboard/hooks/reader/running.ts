// /progress's "Running now" (specs/progress-format.txt): a row for each runner, its label in a fixed column and what it
// does in one line, a second line only for what more there is. A stop or a pause first, then Build (the feature
// runner), Tests (the tests job), Tools (the tools runner), Bugs (the bug runner), Fixes (the tests runner), Rust (the Rust runner), and Errors when an error came back
// after its fix shipped.
import { roomWait } from '../gate.ts'
import type { BoardData, Bugs, Building, Flight, GatePause, Pause, Stage, Stopped, Tools } from '../model.ts'
import { stopWords } from './stop.ts'
import { words as jobWords } from './testsjob.ts'
import { cut, fit, LINE, short } from './text.ts'
import { LANES } from './watchlanes.ts'

type Row = { label: string; lines: string[] }
const LABEL = 8                                     // the label column
const ROOM = LINE - 2 - LABEL                       // what a line has after it

// One stage after the build, in a few words: "scripts parse", "pushed 00:31", "release: v1.76.3 · being cut, 2 of ~4 min"
function shipWords(x: Stage) {
  const name = x.name.toLowerCase()
  if (x.state === 'done') return ({ check: x.detail, push: 'pushed ' + x.value, release: 'released ' + x.value } as Record<string, string>)[name] ?? x.detail
  if (x.state === 'running') return `${name}: ${x.detail}, ${x.value} ${x.unit}`.trimEnd()
  if (x.state === 'failed') return `${name} failed: ${x.detail}`
  return `${name} ${x.detail}`
}

// An item being shipped at the stage it is in (the last one once all are done), and when it is released
function shipping(f: Flight, before: string) {
  const at = f.stages.slice(1).find((x) => x.state !== 'done') ?? f.stages[f.stages.length - 1]!
  return fit(before, f.item, ' (' + f.commit + ') · ' + shipWords(at) + (f.release_eta && at.name !== 'Release' ? ' · release about '
    + f.release_eta : ''), ROOM)
}

// What a runner does: the item it builds (its builder's note after, as far as it goes), the one it ships, the one
// built and next to ship
function doing(b: Building | null | undefined, f: Flight | null | undefined, waiting: string | null | undefined) {
  return [
    ...(b ? [fit('', b.item, ' · ' + b.minutes + (b.expected ? ' of ~' + b.expected : '') + ' min', ROOM) + (b.note ? ' · ' + b.note : '')] : []),
    ...(f?.commit ? [shipping(f, b ? 'shipping ' : '')] : []),
    ...(waiting ? ['built, next to ship: ' + short(waiting)] : []),
  ]
}

// A runner's stop: since when, why, on which item
const stoppedWords = (s: Stopped) => {
  const why = 'stopped since ' + s.time + ': ' + s.why
  return s.item && why.length < ROOM - 30 ? fit(why + ' (on "', s.item, '")', ROOM) : why
}

const STATE: Record<string, string> = { off: 'not running (start it with run-queue.sh start)', waiting: 'waiting for an item',
  stopping: 'stops after this item', restarting: 'restarts after this item' }

// A runner as a row needs it: its state, what it does, what waits in its list and inbox, its words when it waits for
// work (`idle`) and the lines only it has (`more`)
type Lane = { state: string; stopped?: Stopped | null; paused?: GatePause | null; doing: string[]; count: number; inbox: number
  idle?: string; more?: string[] }

// A runner's lines: what it does and then a state worth saying, else its state and what waits ("11 in its list, 9
// more in the inbox"); then its own lines. `byYou`: the board's Stop stopped everything
function lane(l: Lane, byYou: boolean): string[] {
  let state = STATE[l.state] ?? ''
  if (l.state === 'stopped' && l.stopped) state = stoppedWords(l.stopped)
  else if (l.state === 'off' && byYou) state = 'stopped by you'
  else if (l.state === 'waiting' && l.idle) state = l.idle
  else if (l.state === 'paused') state = roomWait(l.paused || { next_look: '' })
  const waits = l.count || l.inbox ? [(l.count ? l.count + ' in its list' : 'nothing in its list')
    + (l.inbox ? ', ' + l.inbox + (l.count ? ' more' : '') + ' in the inbox' : '')] : []
  const lines = l.doing.length ? [...l.doing, ...(state && l.state !== 'waiting' ? [state] : [])] : [state || 'running', ...waits]
  return [...lines, ...(l.more || [])]
}

// The inbox files a runner could not apply ('' the feature runner, 'bugs')
const notApplied = (d: BoardData, lane: string) =>
  (d.not_applied || []).filter((n) => n.lane === lane).map((n) => 'inbox at ' + n.time.slice(11) + ': ' + n.text)

// Build: the feature runner, with the tests its builds failed, what shipped past a flaky test and the watchdog
function build(d: BoardData): string[] {
  const r = d.runner
  const now = doing(d.building, d.flight, d.waiting)
  const state = !r.running ? (r.stopped ? 'stopped' : 'off') : r.restarting ? 'restarting' : r.stopping ? 'stopping'
    : r.paused ? 'paused' : now.length ? 'building' : 'waiting'
  const more = [
    ...(r.stopped?.said ? ["its session's last words: " + r.stopped.said] : []),
    ...(!r.running && !r.stopped && !d.stop && r.last ? ['last line: ' + r.last] : []),
    ...(d.failing || []).map((x) => 'failed: ' + x.test + ': ' + x.error),
    ...(d.settled || []).filter((l) => !l.includes('parked')),       // a parked one is under Needs your answer
    ...notApplied(d, ''),
    ...(d.watchdog.since || []).map((l) => 'watchdog: ' + l),
    ...(!d.watchdog.running && !d.stop ? ['watchdog: not running (start it with run-queue.sh start)'] : []),
  ]
  return lane({ state, stopped: r.stopped, paused: r.paused, doing: now, count: d.queue?.count ?? 0, inbox: d.inbox.length,
    idle: (d.queue?.count ? 'between items' : 'waiting for an item') + (r.last ? ' · last: ' + r.last : ''), more }, !!d.stop)
}

const TOOLS_STAGE: Record<string, string> = { build: 'building', check: 'checking: tests and the type check',
  merge: 'waits to land on main', live: "waits for the clone or the runners' restart" }

// Tools: the tools runner and its item in flight at its stage, with its builder's note
function tools(t: Tools, byYou: boolean): string[] {
  const f = t.flight
  const r = t.runner
  if (!f && !r) return []
  const now = f ? [short(f.item) + ' · ' + (TOOLS_STAGE[f.stage] ?? 'live') + (f.note ? ' · ' + f.note : '')] : []
  return lane({ state: r?.state ?? '', stopped: r?.stopped, doing: now, count: t.queue.count, inbox: 0 }, byYou)
}

// Bugs: the bug runner; Test fixes: the tests runner; Rust: the Rust runner, the same with their own words (`inbox`: the lane its inbox files name)
function bugs(b: Bugs, d: BoardData, noun: string, inbox: string): string[] {
  return lane({ state: b.runner.state, stopped: b.runner.stopped, paused: b.runner.paused, doing: doing(b.building, b.flight, b.waiting),
    count: b.queue?.count ?? 0, inbox: (b.inbox || []).length, idle: `waiting for a ${noun} (it looks at main every 5 min)`,
    more: notApplied(d, inbox) }, !!d.stop)
}

// A pause: by you until Resume, or by the health check until the network answers
function pause(p: Pause): string[] {
  return [p.by === 'you' ? 'by you since ' + p.since + ': no Claude session starts until Resume'
    : 'no network since ' + p.since + ': it goes on by itself when the health check is green',
  ...(p.waiting_for.length ? ['not answering: ' + p.waiting_for.join(', ')] : [])]
}

// Each runner paused by you on its own: "the bug runner by you since 21:04: it goes on at Resume"
const ownPauses = (d: BoardData) => LANES.filter((l) => l.pause && d.lane_pauses?.[l.pause])
  .map((l) => l.name + ' by you since ' + d.lane_pauses![l.pause!] + ': it goes on at Resume')

// The errors that came back after their fix shipped, in the last 7 days: how many and the newest, "1 came back this
// week, after v1.156.3: <its item's title>" (the maintainer, 2026-10-12: "not fixing the same thing over and over again")
function cameBack(d: BoardData): string[] {
  const n = d.errors_counts?.came_back ?? 0
  const last = (d.errors || []).find((e) => e.outcome?.kind === 'back')?.outcome
  if (!n || !last) return []
  return [fit(`${n} came back this week, ${n > 1 ? 'the last ' : ''}after ${last.fixedIn || 'its fix'}: `, last.text, '', ROOM)]
}

// A row: its label in the label column, its other lines under its first, each cut to the line
const row = (r: Row) => r.lines.map((l, i) => cut('  ' + (i ? '' : r.label).padEnd(LABEL) + l, LINE))

// The rows with something to say, in their order, as lines
export function running(d: BoardData): string[] {
  const rows: Row[] = [
    { label: 'Stop', lines: d.stop ? stopWords(d.stop) : [] },
    { label: 'Paused', lines: [...(d.pause ? pause(d.pause) : []), ...ownPauses(d)] },
    { label: 'Build', lines: build(d) },
    { label: 'Tests', lines: jobWords(d.tests_job) },
    { label: 'Tools', lines: d.tools ? tools(d.tools, !!d.stop) : [] },
    { label: 'Bugs', lines: d.bugs ? bugs(d.bugs, d, 'bug', 'bugs') : [] },
    { label: 'Fixes', lines: d.testfix ? bugs(d.testfix, d, 'test', 'testfix') : [] },   // the tests runner's
    { label: 'Rust', lines: d.rust ? bugs(d.rust, d, 'Rust item', 'rust') : [] },
    { label: 'Errors', lines: cameBack(d) },
  ]
  return rows.flatMap(row)
}
