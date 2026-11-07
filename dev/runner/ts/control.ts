// The maintainer's switches (they were run-queue.sh's start, start-tools, stop, stop-bugs, stop-tools, pause, resume,
// status, stop-tests, stop-errors and unwatch): which tmux session runs which loop, each started once; the runners
// stopped after their items; Pause and Resume; the status in a few lines. Pure: the runner's world comes in as a
// ControlWorld, the real one from commands.mjs (controlworld.mjs).
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { BUGS as BUG_TAG, REFACTOR as REFACTOR_TAG, TESTFIX as TESTFIX_TAG, TOOLS as TOOLS_TAG } from '../../devboard/hooks/reader/lanes.ts'
import { ALL, held, heldWords, HOLDS, holdsRead, oldNames, oldPauseAt, OFF_WHY, WATCHDOG_KEY, type Kind, type Stop } from
  '../../devboard/hooks/reader/holds.ts'
import { idOf, LANE_IDS, laneBy, LANE_ROWS, type LaneId } from '../../devboard/hooks/reader/lanetable.ts'
import { lockOf, lockStatus } from '../../devboard/hooks/reader/originlock.ts'
import { BUGS, ERRORS, HEALTH, LANES, PAUSE_LANES, QUEUE, RUNNER_PAUSES, REFACTOR, TESTFIX, TESTS, TOOLS } from
  '../../devboard/hooks/reader/watchlanes.ts'
import { buildersOf, REFACTOR2 } from './builders.ts'
import { addHeld, heldStart } from './heldflight.ts'
import { REACHED } from './pauseat.ts'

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
  markHere(lane: string, title: string): void       // the lane's "pause here" mark (<lane>: its state name); '' takes it away
  append(name: string, line: string): void          // a line added to state/<name>
  named(start: string): string[]                    // the files in state/ whose names begin so, in name order
  forgetSeen(): void                                // every lane's seen mark gone (lane-<lane>.json)
  pids(lane?: string): string[]                     // the pids the runners' sessions wrote (sessions/*.pid); with
  // <lane> (queue, bugs, testfix, tools, refactor), only that runner's: the sessions its own Pause holds
  end(pid: string): void                            // that process ended (kill)
  tail(n: number): string[]                         // queue.log's last <n> lines
  say(line: string): void                           // a queue.log line
  print(line: string): void                         // to the caller
  now(): Date
  sleep(seconds: number): void
  board: boolean                                    // the dev board ran the command (its calls set PRW_BY=board)
}

// Who did it, for queue.log (the maintainer, 2026-10-27: "isn't there a log on devboard actions? marked by you or by
// me"): a board press is the maintainer's, a command from a shell is Claude's
export const whoIs = (w: Pick<ControlWorld, 'board'>) => (w.board ? 'by you, on the board' : 'by Claude, from the command line')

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
// for the watchdog; <value> '' takes the hold away, and the old file that said it too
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

// <lane>'s "pause here" line taken away (its mark, and the file of before)
const clearHere = (w: Pick<ControlWorld, 'markHere' | 'remove'>, lane: string) => {
  w.markHere(lane, '')
  w.remove(oldPauseAt(lane))
}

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
  setWait(w, keyOf(name), '')                       // turned off by you (turnOff): on again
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

// run-queue.sh start-<each runner's name> (the board's Start on a runner's row): that runner alone runs, its stop gone;
// the others stay as they are (start-refactor starts the Refactor lane's second builder too)
export const STARTS: Record<string, { name: string; said: string }> = {
  'start-queue': { name: QUEUE, said: 'the runner runs' },
  'start-bugs': { name: BUGS, said: 'the bug runner runs' },
  'start-testfix': { name: TESTFIX, said: 'the tests runner runs' },
  'start-tools': { name: TOOLS, said: 'the tools runner runs' },
  'start-refactor': { name: REFACTOR, said: 'the Refactor runner runs' },
}
// A Start press says "started:", never "start:": the readers take every " start: " line for an item's build start
export function startOne(w: ControlWorld, command: string) {
  const how = STARTS[command]!
  startRunner(w, how.name)
  if (how.name === REFACTOR) startSecondRefactor(w)
  w.say(`${laneBy('tmux', how.name)?.tag ?? ''}started: ${how.said}, ${whoIs(w)}`)
  w.print(`${how.said}: tmux attach -t ${how.name}`)
}

// run-queue.sh start-tests (the board's Start on the Tests job card): the tests job runs, whatever turned it off
export function startTests(w: ControlWorld) {
  startLoop(w, TESTS)
  w.say(`tests: started: the tests job runs, ${whoIs(w)}`)
  w.print(`the tests job runs: tmux attach -t ${TESTS}`)
}

// run-queue.sh stop-<each runner's name>: that runner stops after the item it runs now; one a
// restart waits for loses its mark, so it stays stopped too. (run-queue.sh stop is the board's Stop after: stop.ts)
export const STOPS: Record<string, { name: string; said: string }> = {
  'stop-bugs': { name: BUGS, said: 'the bug runner stops after the item it runs now' },
  'stop-testfix': { name: TESTFIX, said: 'the tests runner stops after the item it runs now' },
  'stop-tools': { name: TOOLS, said: 'the tools runner stops after the item it runs now' },
  'stop-refactor': { name: REFACTOR, said: 'the Refactor runner stops after the item it runs now' },
}
export function stopAfter(w: ControlWorld, command: string) {
  const how = STOPS[command]!
  setHold(w, 'stopped', keyOf(how.name), { at: isoSeconds(w.now()), why: '' })
  w.remove(MARK + how.name)
  if (how.name === REFACTOR) w.remove(MARK + REFACTOR2)
  w.say(`stop: ${how.said}, ${whoIs(w)}`)
  w.print(how.said)
}

// run-queue.sh stop-tests, stop-errors, unwatch: that loop ends now (start starts it), marked off so the watchdog
// leaves it; the errors loop's batch comes again at its next start
export const OFFS: Record<string, { name: string; what: string }> = {
  'stop-tests': { name: TESTS, what: 'the tests job' },
  'stop-errors': { name: ERRORS, what: 'the errors loop' },
  unwatch: { name: WATCHDOG, what: 'the watchdog' },
}
export function turnOff(w: ControlWorld, command: string) {
  const off = OFFS[command]!
  setWait(w, keyOf(off.name), OFF_WHY)
  w.kill(off.name)
  if (off.name === WATCHDOG) w.forgetSeen()         // what goes wrong while
  // it is off is yours: started again, it looks only at what comes after
  w.say(`stop: ${off.what} is off, ${whoIs(w)}`)
  w.print(`${off.what} is off (start turns it on)`)
}

// The dev board's Pause: the Claude sessions stop now, kept; suites and pushes go on. With <lane> (queue, bugs, testfix, tools, refactor:
// an In flight card's Pause; the maintainer, 2026-10-09: "pause not stop, is it possible to pause and resume their
// work, so that they don't start over again?"): that runner's only, the others go on; its line in its own lines.
// tests: the Tests card's Pause (pauseTests). 2 for a lane that is none
export function pause(w: ControlWorld, lane = '') {
  if (!known(w, lane)) return 2
  setHold(w, 'paused', lane ? idOf(lane) : ALL, isoSeconds(w.now()))
  if (lane === 'tests') return pauseTests(w)
  for (const pid of w.pids(lane)) w.end(pid)
  w.say(lane ? `${tagOf(lane)}paused ${whoIs(w)}: ${runnerOf(lane)}'s Claude session stops now and goes on at Resume`
    : `paused ${whoIs(w)}: the Claude sessions stop now and go on at Resume`)
  w.print(lane ? `${runnerOf(lane)} paused` : 'paused')
  return 0
}

// The tests job's own Pause: the suite running now ends (its tmux session ended and started again: the job then
// starts none until Resume, testsworld.mjs); a job that runs no suite naps on, held at its next look; one that does not
// run stays so
function pauseTests(w: ControlWorld) {
  w.say(`tests: paused ${whoIs(w)}: the suite running now ends; at Resume the newest release is tested`)
  if (/"state":\s*"running"/.test(w.read('tests-job.json')) && w.has(TESTS)) {
    w.kill(TESTS)
    startLoop(w, TESTS)
  }
  w.print('the tests job paused')
  return 0
}

// Resume, of that runner or of the header's Pause; a runner paused on its own stays so until its own Resume. The tests
// job's: it looks again within its nap of 2 min. A runner's Resume under the top Pause (the maintainer, 2026-10-27: "it's
// not a global pause anymore"): the top Pause ends and every other runner is paused on its own
export function resume(w: ControlWorld, lane = '') {
  if (!known(w, lane)) return 2
  const since = heldStart(w)                         // the tools build's clock stops at a pause: its time is kept
  const underTop = !!lane && lane !== 'tests' && ALL in holdsOf(w).holds.paused
  if (underTop) pauseOthers(w, lane)
  setHold(w, 'paused', lane ? idOf(lane) : ALL, '')
  if (underTop) setHold(w, 'paused', ALL, '')
  if (lane && holdsOf(w).holds.waiting[idOf(lane)]?.startsWith(REACHED)) {   // a runner at its Pause here goes on: the line is taken away
    clearHere(w, lane)
    setWait(w, idOf(lane), '')
  }
  if (!lane || lane === 'tools') addHeld(w, since)
  if (lane !== 'tests') endForRestart(w, lane)
  if (lane === 'tests') {
    w.say(`tests: resumed ${whoIs(w)}`)
    w.print('the tests job resumed: it tests the newest release within 2 min')
    return 0
  }
  w.say(`${tagOf(lane)}resumed ${lane ? runnerOf(lane) : 'every runner'}, ${whoIs(w)}`)
  const paused = holdsOf(w).holds.paused
  const still = underTop ? [] : PAUSE_LANES.filter((l) => l !== lane && idOf(l) in paused).map(runnerOf)
  const top = underTop ? "; the top line's Pause is over, the other runners are paused on their own" : ''
  w.print(`${lane ? `${runnerOf(lane)} resumed (it goes` : 'resumed (each runner goes'} on once the health check is ` +
    `green${top}${still.length ? `; still paused on its own: ${still.join(', ')}` : ''})`)
  return 0
}

// A runner resumed whose restart waits (its mark) ends its old loop, so the restart wait starts it on the new code at
// once: a paused loop never ends by itself (2026-10-30: a resumed bug runner built on code from 02:30). One still paused stays
function endForRestart(w: ControlWorld, lane: string) {
  const paused = holdsOf(w).holds.paused
  for (const r of RUNNERS) {
    if (lane && r.id !== idOf(lane)) continue
    if (w.has(r.name) && w.there(MARK + r.name) && !(r.id in paused)) w.kill(r.name)
  }
}

// Every runner but <lane> paused on its own; the ones already so keep their time
function pauseOthers(w: ControlWorld, lane: string) {
  const paused = holdsOf(w).holds.paused
  for (const l of RUNNER_PAUSES) if (l !== lane && !(idOf(l) in paused)) setHold(w, 'paused', idOf(l), isoSeconds(w.now()))
}

// The dev board's ‖ "pause here" on a queue's row (pauseat.ts): <lane>'s runner waits before the item <title>; no
// title takes the mark away (its line's ×). The mark is the lane's own, in its marks file. 2 for a lane that is none
export function pauseAt(w: Pick<ControlWorld, 'markHere' | 'remove' | 'say' | 'print' | 'board'>, lane: string, title: string) {
  if (!(RUNNER_PAUSES as readonly string[]).includes(lane)) {
    w.print(`no runner ${lane}: queue, bugs, testfix, tools or refactor`)
    return 2
  }
  if (title.trim()) w.markHere(lane, title.trim())
  else clearHere(w, lane)
  const who = runnerOf(lane)
  w.say(`${tagOf(lane)}${title.trim() ? `pause here set: ${who} waits before "${title.trim()}"` : `pause here taken away for ${who}`}, ${whoIs(w)}`)
  w.print(title.trim() ? `${who} waits before "${title.trim()}"` : `${who}: no pause here`)
  return 0
}

const runnerOf = (lane: string) => LANES.find((l) => l.pause === lane)?.name ?? lane   // "the bug runner"
const TAGS: Record<string, string> = { bugs: BUG_TAG, testfix: TESTFIX_TAG, tools: TOOLS_TAG, refactor: REFACTOR_TAG }
const tagOf = (lane: string) => TAGS[lane] ?? ''   // its queue.log lines'

// No lane, or one that pauses (the lanes table's runners and the tests job); else said
function known(w: ControlWorld, lane: string) {
  if (!lane || (PAUSE_LANES as readonly string[]).includes(lane)) return true
  w.print(`nothing called ${lane} pauses: ${PAUSE_LANES.slice(0, -1).join(', ')} or ${PAUSE_LANES.at(-1)}`)
  return false
}

// run-queue.sh status: what runs, the tests job's state, who holds the lock on origin, the log's last lines
export function status(w: ControlWorld) {
  const { holds, stopped } = holdsOf(w)
  const lineOf = (id: LaneId) => {                 // '<label>: running', or why it is held; never 'running' while held
    const row = laneBy('id', id)!
    const x = held(holds, stopped, id)
    if (x.held === 'running') return `${row.label}: ${w.has(row.tmux!) ? 'running' : 'not running'}`
    return `${row.label}: ${w.has(row.tmux!) ? '' : 'not running, '}${heldWords(x)}`
  }
  for (const r of LANE_ROWS.filter((x) => x.kind === 'runner')) w.print(lineOf(r.id))
  const job = held(holds, stopped, 'suite').held === 'running' && w.has(TESTS)   // a job that runs, held by nothing, says its state
  w.print(job ? `${laneBy('id', 'suite')!.label}: ${w.read('tests-job.json').replace(/[\n ]/g, '').slice(0, 160)}` : lineOf('suite'))
  w.print(lineOf('errors'))
  w.print(lockStatus(lockOf(w.read('origin-lock.json')), w.now()))
  for (const line of w.tail(8)) w.print(line)
}
