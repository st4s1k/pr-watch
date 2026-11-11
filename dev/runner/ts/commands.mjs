// run-queue.sh's commands, by node (run-queue.sh and runner/tools-runner.sh hand their arguments to cli.mjs): the
// switches node keeps (control.ts), the watchdog (watchdog.ts), the loops (the health loop is Rust's), and
// the shipping by hand. Each: its arguments as its usage says them (<needed>, [not needed]); run gives its exit
// status (none: 0). What each does: its help.
import { writeFileSync } from 'node:fs'
import { basename } from 'node:path'
import { nextestFailures } from './cargo.ts'
import { laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { queueBugs } from './bugitems.ts'
import { buildLoop } from './buildloop.ts'
import { takeCargoLock } from './cargoworld.mjs'
import { buildWorld } from './buildworld.mjs'
import { partBuilt } from './partbuilt.ts'
import { controlWorld } from './controlworld.mjs'
import { errorsLoop } from './errorsloop.ts'
import { errorsWorld } from './errorsworld.mjs'
import * as queuedir from './queuedir.mjs'
import { fixByHand } from './fix.ts'
import { park } from './park.ts'
import { pushAndRelease, releaseAgain } from './push.ts'
import { sessionIn } from './sessionworld.mjs'
import { ship } from './ship.ts'
import { markPushedIn } from './shipmark.ts'
import { shipWorld } from './shipworld.mjs'
import { sonarCheck } from './sonarcheck.ts'
import { sonarCheckWorld } from './sonarcheckworld.mjs'
import { containerName, linuxTest } from './linuxtest.ts'
import { linuxWorld } from './linuxtestworld.mjs'
import { finderPass } from './finder.ts'
import { finderWorld } from './finderworld.mjs'
import { systemsDay } from './systemsday.ts'
import { systemsDayWorld } from './systemsdayworld.mjs'
import { testsJob } from './testsloop.ts'
import { testsWorld } from './testsworld.mjs'
import { toolsLoop } from './toolsloop.ts'
import { toolsWorld } from './toolsworld.mjs'
import { pastLines } from './logrotateworld.mjs'
import { loopExit, untilStop } from './untilstop.ts'
import { unvip, vip } from './vip.ts'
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

const by = (help, run) => ({ args: '', help, run })   // a command with no arguments

export const COMMANDS = {
  vip: { args: '<queue|bugs|testfix|tools|refactor> <item name or title start>',
    help: 'mark an item VIP: it builds first in its lane, in the order marked, past the usage gate and the Bugs wait only.\nPause, Pause here and Stop still hold it (runner/ts/vip.ts).',
    run: ([lane = '', ...start]) =>
      vip({ ...control(), items: (folder) => queuedir.items(folder) }, lane, start.join(' ')) },
  unvip: { args: '<queue|bugs|testfix|tools|refactor> <item name or title start>',
    help: 'take the VIP mark off an item (runner/ts/vip.ts).',
    run: ([lane = '', ...start]) =>
      unvip({ ...control(), items: (folder) => queuedir.items(folder) }, lane, start.join(' ')) },
  // the answer file: the ship beside the next build (buildworld.mjs), so a session that started is not run again; the
  // title: its item's as its build started, so a park finds the item
  ship: { args: '<sha> [answer file] [title]',
    help: "the runner's second half by hand: the checks, the push and the release of a built commit.\nExit 0 shipped, 2 parked or tried again, 1 held back or not pushed. The answer file gets the word.",
    run: async ([sha, end = '', title = '']) => {
      const how = await ship(shipWorld(f, end), sha, title)
      if (end) writeFileSync(end, how + '\n')
      return EXIT[how]
    } },
  park: { args: '<sha|-> <why> [title] [app|bugs|tests|tools]',
    help: "an item out of the queue: its file moves to dev/queue/parked/<lane>/ with the why, its build is kept at refs/parked/<slug>,\nand the queue goes on. The lane is the queue folder of the board's row.",
    run: ([sha, why, title = '', lane = '']) => (park(shipWorld(f, '', lane), sha, why, title) ? 0 : 1) },
  push: { args: '<sha>',
    help: "the doctor's push: that commit pushed to main and released; the item in flight leaves its queue too.",
    run: async ([sha]) => {
      const w = shipWorld(f)
      if (!(await pushAndRelease(w, sha))) return 1
      markPushedIn([w, ...queuedir.LANES.map((folder) => shipWorld(f, '', folder))], sha)   // any lane's queue
      return 0
    } },
  release: by("main's head cut as the next release (the watchdog, once a doctor fixed a failed one).",
    () => releaseAgain(shipWorld(f))),
  fix: { args: '<sha> <failing log>',
    help: 'one fix session on a commit whose full suite failed, in the fix folder; READY ships the fixed commit, then the loop goes on.',
    run: ([sha, log]) => fixByHand({ fix: f.fix, fixTree: (s) => shipWorld(f).fixTree(s),
      session: sessionIn(f, f.repo), ship: (s) => ship(shipWorld(f), s), loop, say: sayer(f) }, sha, log) },
  watch: by("the watchdog: every lane's trouble gets a doctor session (specs/watchdog.md). start starts it.",
    () => watch(watchWorld(f))),
  'systems-day': by("the three systems' daily run on main's head, when it changed crates/ since the last one: a system that fails is a\nline in the log and a dev board notification (and a fix item in the Refactor lane when QUEUE_FIX_ITEMS in systemsday.ts is on),\none that is silent a line in the log. The watchdog starts it once a day, in tmux pr-watch-systems.",
    () => systemsDay(systemsDayWorld(f))),
  'refactor-find': by('the Refactor lane\'s finder pass: with no Refactor item queued, the worst measures (clippy pedantic lints, biggest files) become up to 3 items, each with its gain as a number.\nThe watchdog starts it once a day, in tmux pr-watch-finder.',
    () => finderPass(finderWorld(f))),
  tests: by('the tests job: each new release tested beside the builds, one at a time; what still fails in the rerun is queued for the tests runner.\nIts state is in state/tests-job.json. start starts it.',
    () => {
      const w = testsWorld(f)
      return untilStop(w, 'the tests job', 'tests: stopped by you', () => testsJob(w))
    }),
  errors: by("the errors loop: PR Watch's new error records triaged by one short session per batch (state/errors.json). start starts it.",
    () => {
      const w = errorsWorld({ ...f, tag: 'errors: ' })
      return untilStop(w, 'the errors loop', 'stopped by you', () => errorsLoop(w))
    }),
  'queue-bugs': { args: '<tag> <suite log>',
    help: 'each failed test in the suite log is queued for the tests runner (an S · bug item), unless one is queued already.',
    run: ([tag, log]) => {
      queueBugs(bugWorld(f), tag, log, nextestFailures(logLines(log).join('\n')))
    } },
  'part-built': { args: '<N> <words>',
    help: "a fold's build says it finished part N: one line in the lane's log, \"part N of M built: <words>\" (M: the fold's part files).\nExit 1 when the lane builds no fold or N is out of range.",
    run: ([n, ...words]) => {
      const folder = laneBy('env', f.lane)?.folder ?? 'app'   // the lane's queue folder (the tools lane too)
      const own = (l) => (f.tag ? l.slice(17).startsWith(f.tag) : !l.slice(17).startsWith('['))   // this lane's own lines
      return partBuilt({ lines: () => pastLines(f.log).filter(own),   // the kept days too: a fold can start yesterday
        parts: (title) => queuedir.partsOf(folder, queuedir.find(folder, title)), say: sayer(f), warn: (l) => console.error(l) }, n, words.join(' '))
    } },
  'sonar-check': { args: '<worktree>',
    help: 'the SonarQube look of a build, on its worktree: one line per new issue, then a last line that starts with Sonar:.\nAlways exit 0.',
    run: ([dir]) => { sonarCheck(sonarCheckWorld(f, dir)) } },
  'linux-test': { args: '<worktree>',
    help: "cargo test of the folder's Rust workspace on Linux in one named Docker container (prw-linux-test-<lane>), always removed: at the end, on a failure, past its limit, or when this command is stopped.\nLast line: Linux: green, fails, timed out or skipped. Exit 0 green, 1 not.",
    run: async ([dir]) => {
      const name = containerName(process.env.LANE ?? '')
      const w = linuxWorld(dir, name)
      const free = takeCargoLock(f, `Linux tests of ${basename(dir)}`)   // one full cargo test run at a time on this Mac
      const stop = (signal) => () => { try { w.remove(name) } finally { free(); process.exit(128 + signal) } }
      process.on('SIGTERM', stop(15))
      process.on('SIGINT', stop(2))
      process.on('SIGHUP', stop(1))
      try {
        const last = await linuxTest(w, process.env.LANE ?? '')
        return last === 'Linux: green' ? 0 : 1
      } finally {
        free()
      }
    } },
  loop: by('the runner loop for LANE (feature, bug, tests, Refactor or tools), one queue item at a time; start runs it in tmux.',
    loop),
}
