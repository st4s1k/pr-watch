// The dev tools that run in Rust (board-window/src/cmds/, as `prw-dev run <name>`): node hands their words to the program last
// built, so hooks, skills and the runners that call them through cli.mjs change nothing. Its exit status is the program's.
// A program that lacks the command (older than the move) exits 75: it is built once and asked again, except `usage`, which
// never builds (a hook has 2 minutes). Run by cli.mjs.
import { spawnSync } from 'node:child_process'
import { closeSync, existsSync, mkdirSync, openSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { programOf } from './boardread.mjs'

export const RUST = new Set(['usage', 'progress', 'health-check', 'tools-flight', 'live', 'queuedir', 'queue-add', 'unpark', 'inbox-take', 'target-sweep', 'test-sweep',
  // the runners' switches (board-window/src/control/)
  'pause', 'resume', 'pause-at', 'status', 'start-queue', 'start-bugs', 'start-testfix', 'start-tools', 'start-refactor', 'start-tests', 'stop-bugs', 'stop-testfix', 'stop-tools', 'stop-refactor', 'stop-tests', 'stop-errors', 'unwatch',
  // the starts (the second slice of part 5) and the stops (the third)
  'start', 'boot', 'restart', 'restart-wait', 'stop', 'stop-all', 'stop-wait',
  // the health loop, the lock on origin and the logs' daily step (the fourth slice)
  'health-loop', 'origin-lock',
  // health (the fifth slice)
  'health',
  // VIP by hand and a fold's part said (the first slice of part 6)
  'vip', 'unvip', 'part-built',
  // a park and a release by hand, under the ship lock (the second slice; board-window/src/ship/), and the doctor's push (the third)
  'park', 'release', 'push',
  // a build's changelog section and its checks (the fourth; board-window/src/cmds/shipdocs/)
  'ship-docs',
  // the ship of a built commit: its checks, the push and the release (the fifth; board-window/src/ship/ship.rs)
  'ship',
  // one runner session and the settings tool (the sixth; board-window/src/session/)
  'session', 'settings',
  // the groom and the docs sweep whole, with their sessions, and queue-add's fold question (the seventh; cmds/groomrun.rs,
  // cmds/docsweep/sweep.rs, cmds/queuepropose.rs)
  'groom', 'docsweep', 'queue-propose',
  // the tools runner's landing: its check, the push, the park and the clone's take of main (the eighth; board-window/src/toolsland/)
  'tools-land',
  // the tools runner's loop (the ninth; board-window/src/loops/)
  'tools-loop',
  // a runner's ask at the usage gate (the tenth; board-window/src/loops/gate.rs)
  'gate-ask',
  // every runner's loop, LANE names the runner (the eleventh; board-window/src/loops/build.rs and tools.rs)
  'loop',
  // the tests job (part 7, the third slice; board-window/src/testsjob/): `run-queue.sh tests` stays its command line, which the board finds in ps
  'tests',
  // the errors loop and the error watch (the fourth slice; board-window/src/errors/): `run-queue.sh errors` stays the loop's command line in tmux
  'errors', 'errorwatch',
  // the watchdog (the fifth slice; board-window/src/watchdog/): `run-queue.sh watch` stays its command line in tmux
  'watch'])

// Whether `prw-dev run <name> ...` runs this command, every verb of it
export const handed = (name) => RUST.has(name)
const LACKS = 75                                    // run-queue.sh's word for "the program has no such command"

// Builds the program once, its words appended to state/prw-dev.log. <run>: spawnSync's shape (a test's stand-in)
function build(tools, run, home) {
  mkdirSync(join(tools, 'state'), { recursive: true })
  const log = openSync(join(tools, 'state', 'prw-dev.log'), 'a')
  try {
    run(join(home, '.cargo', 'bin', 'cargo'), ['build', '-q', '--release', '--manifest-path', join(tools, 'board-window', 'Cargo.toml')],
      { stdio: ['ignore', log, log] })
  } finally {
    closeSync(log)
  }
}

// `prw-dev run <name> <args>` in the tools folder <tools>; its exit status. <run>: spawnSync's shape
export function hand(name, args, tools, run = spawnSync, home = process.env.HOME || homedir()) {
  const program = programOf(tools)
  if (!existsSync(program)) {
    console.error('the devboard program is not built: dev/setup.sh board builds it')
    return 1
  }
  const ask = () => run(program, ['run', name, ...args], { stdio: 'inherit', env: { ...process.env, PR_WATCH_TOOLS: tools } }).status ?? 1
  let status = ask()
  if (status === LACKS && name !== 'usage') {
    build(tools, run, home)
    status = ask()
  }
  if (status !== LACKS) return status
  console.error(`prw-dev has no ${name} yet: build it (dev/setup.sh board)`)
  return 1
}
