// Stop and Start on the dev board, beside Pause (it was runner/stop.sh; the maintainer, 2026-10-07: "a [ Stop ] button,
// which would also be a graceful shutdown of all devboard operations and sessions, different from pause ... Stop/Start
// would be a bit more agressive, terminal, still graceful").
//   stopAll now|after   writes state/STOPPED, then the end runs in tmux pr-watch-stop (the caller never waits)
//   stopWait            the end: waits as Stop asked, then every loop ends, then what is left of the runners' sessions
//   startAgain          Start, before run-queue.sh start starts everything: the stop is over
// Stop now: no Claude session and no push starts any more (waits.ts, hold.ts); a push or release under way (the ship
// lock, with a session it needs) or a tools merge (its land lock) finishes; then every loop ends (the three runners,
// the tests job and its suite, the errors loop, the health loop, the watchdog) and every runner session with it, not
// kept for a resume. After the current items: each loop finishes its item and ends by itself, then the same.
// state/STOPPED: "<time> now|after", a "waits: <what>" line for each wait, "ending" and "ended <time>" at the end.
// Kept: the queues (a build's queue change is on main before it starts), the inbox, the logs, the branches; what a
// build left uncommitted goes on a new branch stopped/<folder>-<time>, so the next build starts clean. Never touched:
// the maintainer's own sessions (only a "claude -p" whose pid a runner wrote in sessions/*.pid, and the runners' own
// tmux sessions). Pure: the runner's world comes in as a StopWorld, the real one from commands.mjs (stopworld.mjs).
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { PAUSE_LANES, pauseFile } from '../../devboard/hooks/reader/watchlanes.ts'
import { BUGS, ERRORS, HEALTH, QUEUE, RESTART, RUNNERS, STOP, TESTS, TOOLS, WATCHDOG,
  type ControlWorld } from './control.ts'
import { nameOf } from './names.ts'
import { stopsNow } from './waits.ts'

export const LOOK = 5                               // seconds between two looks while the end waits
export const GONE = 10                              // seconds the runners' sessions get to be gone
export const ENDING = 60                            // seconds Start waits for an end that runs

// The loops the end waits for and ends, as the board names them
export const LOOPS: [string, string][] = [[QUEUE, 'the runner'], [BUGS, 'the bug runner'], [TOOLS, 'the tools runner'],
  [TESTS, 'the tests job'], [ERRORS, 'the errors loop'], [WATCHDOG, 'the watchdog']]
const LOCKS = [['.ship.lock', 'a push or release'], ['.tools-land.lock', 'a tools merge']]
export const BUILDS = ['pr-watch-dev', 'pr-watch-bugs', 'pr-watch-fix', 'pr-watch-bugfix']   // under ~/Workspace

export type StopWorld = ControlWorld & {
  workspace: string                                 // ~/Workspace
  alive(pid: string): boolean
  takeSessions(): string[]                          // the runners' Claude sessions still alive (sessions/*.pid: a
  // "claude -p" that started before its file was written), each pid file gone
  keepWork(dir: string, name: string): { branch: string; ok: boolean } | null   // what a build left uncommitted in
  // <dir>, on a new branch stopped/<name>-<time>, the folder left clean; null: nothing to keep
  saveQueue(base: string): void                     // inbox.ts's: that base pushed when it is one WORK.md-only commit
  testsOff(): void                                  // tests-job.json: off
  clearFlight(): void                               // runner/tools-flight.py clear
}

// run-queue.sh stop-all now|after; pressed again before the end, the latest way counts. Its exit status
export function stopAll(w: StopWorld, how: string): number {
  if (how !== 'now' && how !== 'after') {
    w.print('run-queue.sh stop-all now|after')
    return 2
  }
  if (/^ended /m.test(w.read('STOPPED'))) {
    w.print('stopped already: run-queue.sh start starts everything')
    return 0
  }
  w.write('STOPPED', `${isoSeconds(w.now())} ${how}\n`)
  if (how === 'now') w.say('Stop pressed (now): a push, a release or a tools merge under way finishes, then everything ends')
  else {
    for (const r of RUNNERS) w.touch(r.stop)        // each runner ends after its item
    w.say('Stop pressed (after the current items): each loop finishes its item, then everything ends')
  }
  if (!w.has(STOP)) w.start(STOP, `LANE= ${w.t}/run-queue.sh stop-wait`)
  w.print(`stopping ${how === 'now' ? 'now' : 'after the current items'} (state/STOPPED)`)
  return 0
}

// What Stop now lets finish: a push or release (the ship lock), a tools merge (its land lock)
export function underWay(w: StopWorld) {
  const on = LOCKS.filter(([lock]) => {
    const pid = w.read(`${lock}/pid`).trim()
    return pid !== '' && w.alive(pid)
  }).map(([, what]) => what)
  return on.length ? `${on.join(', ')} under way` : ''
}

// What After the current items waits for: each loop that has not ended yet
export function stillOn(w: StopWorld) {
  const on = LOOPS.filter(([name]) => w.has(name)).map(([, what]) => what)
  return on.length ? `${on.join(', ')}, on their items` : ''
}

// run-queue.sh stop-wait, the end (tmux pr-watch-stop): a restart under way starts no runner again; each wait is said
// once, in STOPPED and queue.log; after Start it ends nothing
export function stopWait(w: StopWorld) {
  w.kill(RESTART)
  for (const mark of w.named('.restart-')) w.remove(mark)
  w.remove('.restarting')
  let said = ''
  while (w.there('STOPPED')) {
    const what = stopsNow(w.read('STOPPED')) ? underWay(w) : stillOn(w)
    if (!what) return endAll(w)
    if (what !== said) {
      w.append('STOPPED', `waits: ${what}`)
      w.say(`waits: ${what}`)
      said = what
    }
    w.sleep(LOOK)
  }
}

// The runners' Claude sessions still alive: ended, not kept for a resume; then up to 10 s for them to be gone
function endSessions(w: StopWorld) {
  let left = w.takeSessions()
  for (const pid of left) w.end(pid)
  for (let n = 0; n < GONE; n++) {
    left = left.filter((pid) => w.alive(pid))
    if (!left.length) return
    w.sleep(1)
  }
}

// What a build left uncommitted in <dir> goes on a branch, said
function keep(w: StopWorld, dir: string, name: string) {
  const kept = w.keepWork(dir, name)
  if (kept?.ok) w.say(`kept what ${nameOf(dir)} had uncommitted: branch ${kept.branch}`)
  else if (kept) w.say(`could not keep what ${nameOf(dir)} had uncommitted (git -C ${dir} status)`)
}

// Every loop ends, then what is left of the runners' sessions; the queue items a killed build had taken and its work
// are kept; the tests job and the tools' In flight say nothing runs
export function endAll(w: StopWorld) {
  w.append('STOPPED', 'ending')
  for (const name of [...LOOPS.map(([n]) => n), HEALTH]) w.kill(name)
  endSessions(w)
  for (const mark of ['.queue-base', '.queue-base-bugs']) {   // its base: the inbox items applied to WORK.md
    const base = w.read(mark).trim()
    if (base) w.saveQueue(base)
    w.remove(mark)
  }
  for (const d of BUILDS) keep(w, `${w.workspace}/${d}`, d)
  keep(w, `${w.t}.wt/runner`, 'tools')
  w.testsOff()
  const flight = w.read('tools-flight.json')
  if (flight.includes('"by": "runner"') && /"stage": "(build|check)"/.test(flight)) w.clearFlight()   // the tools
  w.append('STOPPED', `ended ${isoSeconds(w.now())}`)   // runner builds it again at Start
  w.say('everything ended (stopped by you); Start (run-queue.sh start) starts it all again')
}

// Start: the stop ends. An end that runs finishes first (up to a minute); then STOPPED, the STOP files and every Pause
// go (the header's and each runner's own); run-queue.sh start starts the rest, and each interrupted item is built
// again from scratch
export function startAgain(w: StopWorld) {
  for (let n = 0; n < ENDING; n++) {
    const stopped = w.read('STOPPED')
    if (!/^ending$/m.test(stopped) || /^ended /m.test(stopped)) break
    w.sleep(1)
  }
  w.kill(STOP)
  for (const name of ['STOPPED', ...RUNNERS.map((r) => r.stop), 'PAUSED', ...PAUSE_LANES.map(pauseFile)]) w.remove(name)
  w.say('Start pressed: everything starts again')
}
