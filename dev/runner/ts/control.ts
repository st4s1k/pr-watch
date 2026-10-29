// The maintainer's switches (they were run-queue.sh's start, start-tools, stop, stop-bugs, stop-tools, pause, resume,
// status, stop-tests, stop-errors and unwatch): which tmux session runs which loop, each started once; the runners
// stopped after their items; Pause and Resume; the status in a few lines. Pure: the runner's world comes in as a
// ControlWorld, the real one from commands.mjs (controlworld.mjs).
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { BUGS as BUG_TAG, RUST as RUST_TAG, TESTFIX as TESTFIX_TAG, TOOLS as TOOLS_TAG } from '../../devboard/hooks/reader/lanes.ts'
import { LANE_IDS, laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { lockOf, lockStatus } from '../../devboard/hooks/reader/originlock.ts'
import { BUGS, ERRORS, HEALTH, LANES, PAUSE_LANES, pauseFile, QUEUE, RUNNER_PAUSES, RUST, TESTFIX, TESTS, TOOLS } from
  '../../devboard/hooks/reader/watchlanes.ts'
import { addHeld, heldStart } from './heldflight.ts'
import { pauseAtFile } from './pauseat.ts'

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
  append(name: string, line: string): void          // a line added to state/<name>
  named(start: string): string[]                    // the files in state/ whose names begin so, in name order
  forgetSeen(): void                                // every lane's seen mark gone (lane-<lane>.json)
  pids(lane?: string): string[]                     // the pids the runners' sessions wrote (sessions/*.pid); with
  // <lane> (queue, bugs, testfix, tools, rust), only that runner's: the sessions its own Pause holds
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
export { BUGS, ERRORS, HEALTH, QUEUE, RUST, TESTFIX, TESTS, TOOLS }   // the lanes' (devboard/hooks/reader/watchlanes.ts)
export const RESTART = 'pr-watch-restart'
export const MARK = '.restart-'                     // state/.restart-<tmux session>: that runner restarts (restart.ts)
export const STOP = 'pr-watch-stop'

// Each runner's tmux session and the file that stops it after its item
export const RUNNERS = [{ name: QUEUE, stop: 'STOP' }, { name: BUGS, stop: 'STOP-bugs' },
  { name: TESTFIX, stop: 'STOP-testfix' }, { name: TOOLS, stop: 'STOP-tools' }, { name: RUST, stop: 'STOP-rust' }]

const pauseOf = (w: Pick<ControlWorld, 'there'>, lane: string) => pauseFile(lane, w.there(LANE_IDS))   // its file in state/, by the ids once moved

const NICE = 'nice -n 10 caffeinate -i'             // no idle sleep while it works (the lid still sleeps); nice: the
// Mac's own apps (the dashboard's reads) come first. No utility QoS clamp (2026-10-06): on this M1 Pro it held the
// tests mostly to the 2 efficiency cores, one test 9.1 s against 6.3 s, and the full suite took 44 min (the
// maintainer: "even our services run under 15 min")

// A runner's tmux command; <first>: a built commit the feature, bug, tests or Rust runner ships first (the watchdog's
// restart of a lane whose ship hung); LANE= is the lane's env name in the lanes table ('' for the feature runner)
const runnerCommand = (t: string, name: string, first: string) => {
  if (name === TOOLS) return `LANE=tools ${NICE} ${t}/runner/tools-runner.sh loop`
  const lane = laneBy('tmux', name)?.env
  return `${lane ? `LANE=${lane} ` : ''}FIRST=${first} ${NICE} ${t}/run-queue.sh loop`
}

const once = (w: ControlWorld, name: string, command: string) => {
  w.remove(`.off-${name}`)                          // turned off by you (turnOff): on again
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

// A runner started, its STOP file gone first; false when it runs already
export function startRunner(w: ControlWorld, name: string, first = ''): boolean {
  if (w.has(name)) return false
  w.remove(RUNNERS.find((r) => r.name === name)?.stop ?? 'STOP')
  w.start(name, runnerCommand(w.t, name, first))
  return true
}

// run-queue.sh start [sha]: every loop that does not run starts (the watchdog, the health loop, the errors loop, the
// tests job, the five runners); with a sha the feature runner tests and ships that built commit first
export function startAll(w: ControlWorld, first: string) {
  startWatchdog(w)
  for (const name of [HEALTH, ERRORS, TESTS]) startLoop(w, name)
  startRunner(w, BUGS)
  startRunner(w, TESTFIX)
  startRunner(w, TOOLS)
  startRunner(w, RUST)
  if (!startRunner(w, QUEUE, first)) return w.print(`already running: tmux attach -t ${QUEUE}`)
  if (!w.has(RESTART)) w.remove('.restarting')      // a restart that waits keeps its mark
  w.print(`started: tmux attach -t ${QUEUE} (log: ${w.log})`)
}

// run-queue.sh start-queue, start-bugs, start-testfix, start-tools, start-rust (the board's Start on a runner's row): that runner
// alone runs, its STOP file gone; the others stay as they are
export const STARTS: Record<string, { name: string; said: string }> = {
  'start-queue': { name: QUEUE, said: 'the runner runs' },
  'start-bugs': { name: BUGS, said: 'the bug runner runs' },
  'start-testfix': { name: TESTFIX, said: 'the tests runner runs' },
  'start-tools': { name: TOOLS, said: 'the tools runner runs' },
  'start-rust': { name: RUST, said: 'the Rust runner runs' },
}
export function startOne(w: ControlWorld, command: string) {
  const how = STARTS[command]!
  startRunner(w, how.name)
  w.say(`${laneBy('tmux', how.name)?.tag ?? ''}start: ${how.said}, ${whoIs(w)}`)
  w.print(`${how.said}: tmux attach -t ${how.name}`)
}

// run-queue.sh start-tests (the board's Start on the Tests job card): the tests job runs, whatever turned it off
export function startTests(w: ControlWorld) {
  startLoop(w, TESTS)
  w.say(`tests: start: the tests job runs, ${whoIs(w)}`)
  w.print(`the tests job runs: tmux attach -t ${TESTS}`)
}

// run-queue.sh stop, stop-bugs, stop-testfix, stop-tools, stop-rust: the runners named stop after the item each runs now; one a restart waits
// for loses its mark, so it stays stopped too
export const STOPS: Record<string, { files: string[]; said: string }> = {
  stop: { files: RUNNERS.map((r) => r.stop), said: 'the five runners stop after the item each runs now' },
  'stop-bugs': { files: ['STOP-bugs'], said: 'the bug runner stops after the item it runs now' },
  'stop-testfix': { files: ['STOP-testfix'], said: 'the tests runner stops after the item it runs now' },
  'stop-tools': { files: ['STOP-tools'], said: 'the tools runner stops after the item it runs now' },
  'stop-rust': { files: ['STOP-rust'], said: 'the Rust runner stops after the item it runs now' },
}
export function stopAfter(w: ControlWorld, command: string) {
  const how = STOPS[command]!
  for (const f of how.files) w.touch(f)
  for (const r of RUNNERS) if (how.files.includes(r.stop)) w.remove(MARK + r.name)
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
  w.touch(`.off-${off.name}`)
  w.kill(off.name)
  if (off.name === WATCHDOG) w.forgetSeen()         // what goes wrong while
  // it is off is yours: started again, it looks only at what comes after
  w.say(`stop: ${off.what} is off, ${whoIs(w)}`)
  w.print(`${off.what} is off (start turns it on)`)
}

// The dev board's Pause: the Claude sessions stop now, kept; suites and pushes go on. With <lane> (queue, bugs, testfix, tools, rust:
// an In flight card's Pause; the maintainer, 2026-10-09: "pause not stop, is it possible to pause and resume their
// work, so that they don't start over again?"): that runner's only, the others go on; its line in its own lines.
// tests: the Tests card's Pause (pauseTests). 2 for a lane that is none
export function pause(w: ControlWorld, lane = '') {
  if (!known(w, lane)) return 2
  w.write(lane ? pauseOf(w, lane) : 'PAUSED', isoSeconds(w.now()) + '\n')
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
  const held = heldStart(w)                         // the tools build's clock stops at a pause: its time is kept
  const underTop = !!lane && lane !== 'tests' && w.there('PAUSED')
  if (underTop) pauseOthers(w, lane)
  w.remove(lane ? pauseOf(w, lane) : 'PAUSED')
  if (underTop) w.remove('PAUSED')
  if (!lane || lane === 'tools') addHeld(w, held)
  if (lane === 'tests') {
    w.say(`tests: resumed ${whoIs(w)}`)
    w.print('the tests job resumed: it tests the newest release within 2 min')
    return 0
  }
  w.say(`${tagOf(lane)}resumed ${lane ? runnerOf(lane) : 'every runner'}, ${whoIs(w)}`)
  const still = underTop ? [] : PAUSE_LANES.filter((l) => l !== lane && w.there(pauseOf(w, l))).map(runnerOf)
  const top = underTop ? "; the top line's Pause is over, the other runners are paused on their own" : ''
  w.print(`${lane ? `${runnerOf(lane)} resumed (it goes` : 'resumed (each runner goes'} on once the health check is ` +
    `green${top}${still.length ? `; still paused on its own: ${still.join(', ')}` : ''})`)
  return 0
}

// Every runner but <lane> paused on its own; the ones already so keep their time
function pauseOthers(w: ControlWorld, lane: string) {
  for (const l of RUNNER_PAUSES) if (l !== lane && !w.there(pauseOf(w, l))) w.write(pauseOf(w, l), isoSeconds(w.now()) + '\n')
}

// The dev board's ‖ "pause here" on a queue's row (pauseat.ts): <lane>'s runner pauses before the item <title>; no
// title takes the mark away (its line's ×). 2 for a lane that is none
export function pauseAt(w: Pick<ControlWorld, 'write' | 'remove' | 'say' | 'print' | 'board'>, lane: string, title: string) {
  if (!(RUNNER_PAUSES as readonly string[]).includes(lane)) {
    w.print(`no runner ${lane}: queue, bugs, testfix, tools or rust`)
    return 2
  }
  if (title.trim()) w.write(pauseAtFile(lane), title.trim() + '\n')
  else w.remove(pauseAtFile(lane))
  const who = runnerOf(lane)
  w.say(`${tagOf(lane)}${title.trim() ? `pause here set: ${who} pauses before "${title.trim()}"` : `pause here taken away for ${who}`}, ${whoIs(w)}`)
  w.print(title.trim() ? `${who} pauses before "${title.trim()}"` : `${who}: no pause here`)
  return 0
}

const runnerOf = (lane: string) => LANES.find((l) => l.pause === lane)?.name ?? lane   // "the bug runner"
const TAGS: Record<string, string> = { bugs: BUG_TAG, testfix: TESTFIX_TAG, tools: TOOLS_TAG, rust: RUST_TAG }
const tagOf = (lane: string) => TAGS[lane] ?? ''   // its queue.log lines'

// No lane, or one of the five; else said
function known(w: ControlWorld, lane: string) {
  if (!lane || (PAUSE_LANES as readonly string[]).includes(lane)) return true
  w.print(`nothing called ${lane} pauses: queue, bugs, testfix, tools, rust or tests`)
  return false
}

// run-queue.sh status: what runs, the tests job's state, who holds the lock on origin, the log's last lines
export function status(w: ControlWorld) {
  const on = (name: string) => (w.has(name) ? 'running' : 'not running')
  w.print(on(QUEUE))
  w.print(`bug runner: ${on(BUGS)}`)
  w.print(`tests runner: ${on(TESTFIX)}`)
  w.print(`tools runner: ${on(TOOLS)}`)
  w.print(`Rust runner: ${on(RUST)}`)
  w.print(`tests job: ${w.has(TESTS) ? w.read('tests-job.json').replace(/[\n ]/g, '').slice(0, 160) : 'not running'}`)
  w.print(`errors loop: ${on(ERRORS)}`)
  w.print(lockStatus(lockOf(w.read('origin-lock.json')), w.now()))
  for (const line of w.tail(8)) w.print(line)
}
