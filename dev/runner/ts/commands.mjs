// run-queue.sh's commands, by node (run-queue.sh and runner/tools-runner.sh hand their arguments to cli.mjs): the
// watchdog (watchdog.ts), the errors loop and the jobs (the runners' loops and the health loop are Rust's: `prw-dev run loop`,
// board-window/src/loops/). The shipping (`ship`, `park`, `release` and
// `push`) is Rust's: board-window/src/ship/. Each: its arguments as its usage says them (<needed>, [not needed]); run
// gives its exit status (none: 0). What each does: its help.
import { nextestFailures } from './cargo.ts'
import { queueBugs } from './bugitems.ts'
import { errorsLoop } from './errorsloop.ts'
import { errorsWorld } from './errorsworld.mjs'
import { finderPass } from './finder.ts'
import { finderWorld } from './finderworld.mjs'
import { systemsDay } from './systemsday.ts'
import { systemsDayWorld } from './systemsdayworld.mjs'
import { testsJob } from './testsloop.ts'
import { testsWorld } from './testsworld.mjs'
import { untilStop } from './untilstop.ts'
import { watch } from './watchdog.ts'
import { watchWorld } from './watchworld.mjs'
import { bugWorld, folders, logLines } from './world.mjs'

const f = folders()

const by = (help, run) => ({ args: '', help, run })   // a command with no arguments

export const COMMANDS = {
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
}
