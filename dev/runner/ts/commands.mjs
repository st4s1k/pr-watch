// run-queue.sh's commands, by node (run-queue.sh and runner/tools-runner.sh hand their arguments to cli.mjs): the
// switches (control.ts), Stop and Start (stop.ts), the restart (restart.ts), the watchdog (watchdog.ts), the loops, and
// the shipping by hand. Each: its arguments as its usage says them (<needed>, [not needed]); run gives its exit
// status (none: 0). What each does: run-queue.sh's first lines.
import { spawnSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { KINDS } from '../../devboard/hooks/reader/lanestate.ts'
import { LANE_IDS, LANE_ROWS } from '../../devboard/hooks/reader/lanetable.ts'
import { queueBugs } from './bugitems.ts'
import { buildLoop } from './buildloop.ts'
import { buildWorld } from './buildworld.mjs'
import { pause, pauseAt, resume, RUNNERS, startAll, startOne, startTests, status, stopAfter, turnOff, WATCHDOG } from './control.ts'
import { controlWorld } from './controlworld.mjs'
import { errorsLoop } from './errorsloop.ts'
import { errorsWorld } from './errorsworld.mjs'
import { moveLaneIds } from './laneids.mjs'
import { setLaneMark } from './lanestate.mjs'
import * as queuedir from './queuedir.mjs'
import { fixByHand } from './fix.ts'
import { keepLock } from './originlock.ts'
import { originLockWorld } from './originlockworld.mjs'
import { park } from './park.ts'
import { pushAndRelease, releaseAgain } from './push.ts'
import { restart, restartWait } from './restart.ts'
import { sessionIn } from './sessionworld.mjs'
import { ship } from './ship.ts'
import { markPushedIn } from './shipmark.ts'
import { shipWorld } from './shipworld.mjs'
import { sonarCheck } from './sonarcheck.ts'
import { sonarCheckWorld } from './sonarcheckworld.mjs'
import { startAgain, stopAll, stopWait } from './stop.ts'
import { stopWorld } from './stopworld.mjs'
import { testsJob } from './testsloop.ts'
import { testsWorld } from './testsworld.mjs'
import { tmuxWorld } from './tmux.mjs'
import { toolsLoop } from './toolsloop.ts'
import { toolsWorld } from './toolsworld.mjs'
import { rotate } from './logrotate.ts'
import { logRotateWorld } from './logrotateworld.mjs'
import { loopExit, untilStop } from './untilstop.ts'
import { unvip, vip } from './vip.ts'
import { sleep } from './waitsworld.mjs'
import { watch } from './watchdog.ts'
import { watchWorld } from './watchworld.mjs'
import { bugWorld, folders, logLines, sayer } from './world.mjs'

const f = folders()
const control = () => controlWorld(f)
const EXIT = { shipped: 0, parked: 2, retried: 2, held: 1, unpushed: 1, stopping: 1 }   // ship's answer as its exit status

// The runner's loop (LANE): the feature, bug or tests runner's (FIRST: a built commit shipped first while the next item
// builds on it), or the tools runner's; 0 when it stopped or its queue is done, 1 when stopping
const loop = () => loopExit(sayer(f), () => (f.lane === 'tools' ? toolsLoop(toolsWorld(f))
  : buildLoop(buildWorld(f), process.env.FIRST ?? '')))

// The health loop (run-queue.sh health-loop): the health check every 30 s (the tool health-check writes
// state/health.json): the runners and the dev board read it; and the lock on origin renewed while a runner runs, let
// go once none does (originlock.ts's keepLock), and the logs' daily step (logrotate.ts; a failure is one queue.log
// line, never the loop's end). The check runs as a node of its own, "cli.mjs health-check", which the board's Watch
// finds (devboard/hooks/reader/lanehang.ts)
function health() {
  for (;;) {
    spawnSync(process.execPath, ['--no-warnings', join(f.t, 'runner', 'ts', 'cli.mjs'), 'health-check'],
      { stdio: ['ignore', 'ignore', 'inherit'] })
    keepLock(originLockWorld(f), RUNNERS.some((r) => tmuxWorld.has(r.name)))
    try {
      rotate(logRotateWorld(f))
    } catch (error) {
      sayer(f)(`logs: the daily step failed: ${error.message}`)
    }
    sleep(30)
  }
}

const by = (run) => ({ args: '', run })             // a command with no arguments

// The state files given the lane ids (laneids.mjs), once, while nothing runs; with something running they keep their old
// names (the mark state/.lane-ids decides), and it is said so
function takeLaneIds() {
  const w = control()
  if (w.there(LANE_IDS)) return
  if (LANE_ROWS.some((r) => w.has(r.tmux)) || w.has(WATCHDOG)) {
    console.log('the state files keep their old names until everything has stopped')
    return
  }
  const moved = moveLaneIds(f.t)
  if (moved) {
    queuedir.dropOldPlans()                          // the plans of no queued item
    sayer(f)(`state: the lane ids taken, ${moved} files and keys moved`)
  }
}

export const COMMANDS = {
  start: { args: '[sha]', run: ([first = '']) => {
    if (control().there('STOPPED')) startAgain(stopWorld(f))   // the dev board's Start: the stop is over
    takeLaneIds()
    startAll(control(), first)
  } },
  // the LaunchAgent local.pr-watch-runner at login (dev/setup.sh): start, unless you stopped the runners (the board's
  // Stop, or a new Mac's setup: its runner waits for Start)
  boot: by(() => {
    if (control().there('STOPPED')) return console.log('stopped by you: nothing started (Start starts it all)')
    takeLaneIds()
    startAll(control(), '')
  }),
  'start-queue': by(() => startOne(control(), 'start-queue')),   // one runner alone (the board's Start on its row)
  'start-bugs': by(() => startOne(control(), 'start-bugs')),
  'start-testfix': by(() => startOne(control(), 'start-testfix')),
  'start-tools': by(() => startOne(control(), 'start-tools')),
  'start-rust': by(() => startOne(control(), 'start-rust')),
  'start-tests': by(() => startTests(control())),   // the board's Start on the Tests job card
  stop: by(() => stopAfter(control(), 'stop')),
  'stop-bugs': by(() => stopAfter(control(), 'stop-bugs')),
  'stop-testfix': by(() => stopAfter(control(), 'stop-testfix')),
  'stop-tools': by(() => stopAfter(control(), 'stop-tools')),
  'stop-rust': by(() => stopAfter(control(), 'stop-rust')),
  'stop-all': { args: '<now|after>', run: ([how]) => stopAll(stopWorld(f), how) },
  'stop-wait': by(() => stopWait(stopWorld(f))),
  restart: by(() => restart(control())),
  'restart-wait': by(() => restartWait(control())),
  pause: { args: '[queue|bugs|testfix|tools|rust|tests]', run: ([lane = '']) => pause(control(), lane) },   // no runner: all of them
  resume: { args: '[queue|bugs|testfix|tools|rust|tests]', run: ([lane = '']) => resume(control(), lane) },
  'pause-at': { args: '<queue|bugs|testfix|tools|rust> [<title>]', run: ([lane = '', ...title]) => pauseAt(control(), lane, title.join(' ')) },   // the board's ‖
  // the board's Mark all seen: that lane's mark kept in state/lane-<lane>.json (one writer, under its lock)
  'lane-mark': { args: '<lane> <kind> <text>', run: ([lane = '', kind = '', text = '']) => {
    if (!KINDS.includes(kind)) return 2
    setLaneMark(f.s, lane, kind, text + '\n')
  } },
  // the board's [ VIP ]: the item builds first in its lane, in the order marked, past the gate and the Bugs wait only (vip.ts)
  vip: { args: '<queue|bugs|testfix|tools|rust> <item name or title start>', run: ([lane = '', ...start]) =>
    vip({ ...control(), items: (folder) => queuedir.items(folder) }, lane, start.join(' ')) },
  unvip: { args: '<queue|bugs|testfix|tools|rust> <item name or title start>', run: ([lane = '', ...start]) =>
    unvip({ ...control(), items: (folder) => queuedir.items(folder) }, lane, start.join(' ')) },
  'health-loop': by(health),
  status: by(() => status(control())),
  // the answer file: the ship beside the next build (buildworld.mjs), so a session that started is not run again; the
  // title: its item's as its build started, so a park finds the item
  ship: { args: '<sha> [answer file] [title]', run: async ([sha, end = '', title = '']) => {
    const how = await ship(shipWorld(f, end), sha, title)
    if (end) writeFileSync(end, how + '\n')
    return EXIT[how]
  } },
  park: { args: '<sha|-> <why> [title] [app|bugs|tests|tools]',   // the lane: the queue folder of the board's row
    run: ([sha, why, title = '', lane = '']) => (park(shipWorld(f, '', lane), sha, why, title) ? 0 : 1) },
  push: { args: '<sha>', run: async ([sha]) => {   // the doctor's push: the item in flight leaves the queue too
    const w = shipWorld(f)
    if (!(await pushAndRelease(w, sha))) return 1
    markPushedIn([w, ...queuedir.LANES.map((folder) => shipWorld(f, '', folder))], sha)   // any lane's queue
    return 0
  } },
  release: by(() => releaseAgain(shipWorld(f))),   // main's head cut as the next release (the watchdog, after a doctor)
  fix: { args: '<sha> <failing log>', run: ([sha, log]) => fixByHand({ fix: f.fix, fixTree: (s) => shipWorld(f).fixTree(s),
    session: sessionIn(f, f.repo), ship: (s) => ship(shipWorld(f), s), loop, say: sayer(f) }, sha, log) },
  watch: by(() => watch(watchWorld(f))),
  tests: by(() => {
    const w = testsWorld(f)
    return untilStop(w, 'the tests job', 'tests: stopped by you', () => testsJob(w))
  }),
  'stop-tests': by(() => turnOff(control(), 'stop-tests')),
  errors: by(() => {
    const w = errorsWorld({ ...f, tag: 'errors: ' })
    return untilStop(w, 'the errors loop', 'stopped by you', () => errorsLoop(w))
  }),
  'stop-errors': by(() => turnOff(control(), 'stop-errors')),
  unwatch: by(() => turnOff(control(), 'unwatch')),
  'queue-bugs': { args: '<tag> <suite log>', run: ([tag, log]) => {
    queueBugs(bugWorld(f), tag, log, failedLines(logLines(log)))
  } },
  'sonar-check': { args: '<worktree>', run: ([dir]) => { sonarCheck(sonarCheckWorld(f, dir)) } },   // a build's own SonarQube look, always exit 0
  loop: by(loop),
}
