// run-queue.sh's commands, by node (run-queue.sh and runner/tools-runner.sh hand their arguments to cli.mjs): the
// watchdog (watchdog.ts). The runners' loops and the health loop are Rust's (`prw-dev run loop`, board-window/src/loops/),
// the tests job too (board-window/src/testsjob/), and the errors loop (board-window/src/errors/). The shipping (`ship`, `park`, `release` and
// `push`) is Rust's: board-window/src/ship/. Each: its arguments as its usage says them (<needed>, [not needed]); run
// gives its exit status (none: 0). What each does: its help.
import { watch } from './watchdog.ts'
import { watchWorld } from './watchworld.mjs'
import { folders } from './world.mjs'

const f = folders()

const by = (help, run) => ({ args: '', help, run })   // a command with no arguments

export const COMMANDS = {
  watch: by("the watchdog: every lane's trouble gets a doctor session (specs/watchdog.md). start starts it.",
    () => watch(watchWorld(f))),
}
