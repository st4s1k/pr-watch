// What node still keeps of the maintainer's switches: which tmux session runs which loop, each started once (start, boot,
// the watchdog's restarts), the one writer of the holds (setHold) and the runners' table. The switches themselves (pause,
// resume, pause-at, status, start-<runner>, stop-<runner>, start-tests, stop-tests, stop-errors, unwatch) run in Rust:
// board-window/src/control/ (`prw-dev run <name>`, part 5 of the move to Rust). The tmux commands, setHold and RUNNERS have a
// Rust twin until part 7 (board-window/src/control/runners.rs and holds.rs): change both or neither. Pure: the runner's
// world comes in as a ControlWorld, the real one from commands.mjs (controlworld.mjs).
import { held, HOLDS, holdsRead, oldNames, WATCHDOG_KEY, type Kind, type Stop } from '../../devboard/hooks/reader/holds.ts'
import { LANE_IDS, laneBy, type LaneId } from '../../devboard/hooks/reader/lanetable.ts'
import { BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, TESTFIX, TESTS, TOOLS } from '../../devboard/hooks/reader/watchlanes.ts'
import { buildersOf, REFACTOR2 } from './builders.ts'

export type TmuxWorld = {
  has(name: string): boolean                        // that tmux session runs
  start(name: string, command: string): void        // started detached: the caller never waits
  kill(name: string): void
  running(pattern: string): boolean                 // a process whose command line matches runs (pgrep -f)
}

export type ControlWorld = TmuxWorld & {
  t: string                                         // the tools root
  log: string                                       // state/queue.log
  there(name: string): boolean                      // state/<name> is there
  touch(name: string): void
  remove(name: string): void
  read(name: string): string                        // state/<name>, '' when none
  write(name: string, text: string): void
  update(name: string, change: (record: Record<string, unknown>) => void): void   // state/<name>'s JSON changed in place, under a lock
  append(name: string, line: string): void          // a line added to state/<name>
  named(start: string): string[]                    // the files in state/ whose names begin so, in name order
  end(pid: string): void                            // that process ended (kill)
  say(line: string): void                           // a queue.log line
  print(line: string): void                         // to the caller
  now(): Date
  sleep(seconds: number): void
  board: boolean                                    // the dev board ran the command (its calls set PRW_BY=board)
}

export const WATCHDOG = 'pr-watch-watchdog'
export { BUGS, ERRORS, HEALTH, QUEUE, REFACTOR, TESTFIX, TESTS, TOOLS }   // the lanes' (devboard/hooks/reader/watchlanes.ts)
export const RESTART = 'pr-watch-restart'
export const MARK = '.restart-'                     // state/.restart-<tmux session>: that runner restarts (restart.ts)
export const STOP = 'pr-watch-stop'

// Each runner's tmux session and its lane id
export const RUNNERS = [{ name: QUEUE, id: 'app' }, { name: BUGS, id: 'bugs' }, { name: TESTFIX, id: 'tests' },
  { name: TOOLS, id: 'tools' }, { name: REFACTOR, id: 'refactor' }, { name: REFACTOR2, id: 'refactor' }] as const

type Reading = Pick<ControlWorld, 'there' | 'read'>
type Writing = Pick<ControlWorld, 'there' | 'read' | 'remove' | 'update'>

// The holds as they read now (holds.json, and the old files still there; holds.ts), and the Stop's text
export const holdsOf = (w: Reading) => holdsRead((name) => (w.there(name) ? w.read(name) : null))

// How a lane is held now (holds.ts's held)
export function heldOf(w: Reading, lane: LaneId) {
  const { holds, stopped } = holdsOf(w)
  return held(holds, stopped, lane)
}

// The one writer of the holds (state/holds.json, under a lock): <lane> is a lane id, ALL for the top Pause, WATCHDOG_KEY
// for the watchdog; <value> '' takes the hold away, and the old file that said it too. Its Rust twin: control/holds.rs
export function setHold(w: Writing, kind: Kind, lane: string, value: string | Stop) {
  const old = oldNames(kind, lane, w.there(LANE_IDS))
  const now = holdsOf(w).holds[kind][lane]
  if (value === '' && now === undefined) return
  if (JSON.stringify(now) === JSON.stringify(value)) return    // nothing changes: no write
  if (value === '') for (const name of old) w.remove(name)
  w.update(HOLDS, (record) => {
    const part = (record[kind] ??= {}) as Record<string, unknown>
    if (value === '') delete part[lane]
    else part[lane] = value
  })
  if (value !== '') for (const name of old) w.remove(name)
}

// A runner's wait by a rule, with its words ('' ends it)
export const setWait = (w: Writing, lane: string, why: string) => setHold(w, 'waiting', lane, why)

// A loop's key in the waits: its lane id, else the watchdog's
export const keyOf = (tmux: string) => (RUNNERS.find((r) => r.name === tmux) ?? laneBy('tmux', tmux))?.id ?? WATCHDOG_KEY

const NICE = 'nice -n 10 caffeinate -i'             // no idle sleep while it works (the lid still sleeps); nice: the
// Mac's own apps (the dashboard's reads) come first. No utility QoS clamp (2026-10-06): on this M1 Pro it held the
// tests mostly to the 2 efficiency cores, one test 9.1 s against 6.3 s, and the full suite took 44 min (the
// maintainer: "even our services run under 15 min")

// A runner's tmux command; <first>: a built commit the feature, bug, tests or Refactor runner ships first (the watchdog's
// restart of a lane whose ship hung); LANE= is the lane's env name in the lanes table ('' for the feature runner)
const runnerCommand = (t: string, name: string, first: string) => {
  if (name === TOOLS) return `LANE=tools ${NICE} ${t}/runner/tools-runner.sh loop`
  if (name === REFACTOR2) return `LANE=refactor BUILDER=2 FIRST=${first} ${NICE} ${t}/run-queue.sh loop`   // the Refactor lane's second builder
  const lane = laneBy('tmux', name)?.env
  return `${lane ? `LANE=${lane} ` : ''}FIRST=${first} ${NICE} ${t}/run-queue.sh loop`
}

const once = (w: ControlWorld, name: string, command: string) => {
  setWait(w, keyOf(name), '')                       // turned off by you (the Rust stop-tests, stop-errors, unwatch): on again
  if (!w.has(name)) w.start(name, command)
}

// The loops beside the runners and their tmux commands: the health check every 30 s (the runners and the dev board
// read health.json), PR Watch's new error records triaged, the full suite on each release
const LOOPS: Record<string, (t: string) => string> = {
  [HEALTH]: (t) => `${t}/run-queue.sh health-loop`,
  [ERRORS]: (t) => `nice -n 10 ${t}/run-queue.sh errors`,
  [TESTS]: (t) => testsCommand(t),
}

// That loop started, once
export const startLoop = (w: ControlWorld, name: string) => once(w, name, LOOPS[name]!(w.t))

export const testsCommand = (t: string) => `${NICE} ${t}/run-queue.sh tests`   // its own start again too
export const watchdogCommand = (t: string) => `${NICE} ${t}/run-queue.sh watch`   // awake while it watches
export const startWatchdog = (w: ControlWorld) => once(w, WATCHDOG, watchdogCommand(w.t))

// A runner started, its stop and its old wait gone first; false when it runs already
export function startRunner(w: ControlWorld, name: string, first = ''): boolean {
  if (w.has(name)) return false
  w.remove(MARK + name)                             // started by hand: its old restart mark would end it again
  const id = keyOf(name)
  setHold(w, 'stopped', id, '')
  setWait(w, id, '')
  w.start(name, runnerCommand(w.t, name, first))
  return true
}

// The Refactor lane's second builder started, unless state/sessions.json says one builder (builders.ts)
const startSecondRefactor = (w: ControlWorld) => {
  if (buildersOf(w.read('sessions.json'), 'refactor') === 2) startRunner(w, REFACTOR2)
}

// run-queue.sh start [sha]: every loop that does not run starts (the watchdog, the health loop, the errors loop, the
// tests job, each runner); with a sha the feature runner tests and ships that built commit first
export function startAll(w: ControlWorld, first: string) {
  startWatchdog(w)
  for (const name of [HEALTH, ERRORS, TESTS]) startLoop(w, name)
  startRunner(w, BUGS)
  startRunner(w, TESTFIX)
  startRunner(w, TOOLS)
  startRunner(w, REFACTOR)
  startSecondRefactor(w)
  if (!startRunner(w, QUEUE, first)) return w.print(`already running: tmux attach -t ${QUEUE}`)
  if (!w.has(RESTART)) w.remove('.restarting')      // a restart that waits keeps its mark
  w.print(`started: tmux attach -t ${QUEUE} (log: ${w.log})`)
}
