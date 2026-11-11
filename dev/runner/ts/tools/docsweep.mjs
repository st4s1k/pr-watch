// run-queue.sh docsweep: the daily docs sweep (the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything
// up to date, images docs etc"; the session itself: runner/ts/docsweep.ts). Its record and its queue item (begin, drift, picture,
// queue) run in Rust: board-window/src/cmds/docsweep/, which cli.mjs hands them to (rusttool.mjs). This file keeps the two that
// start a session, until parts 5 and 6:
//
//   docsweep run [--now]   runs the sweep session in this process
//   docsweep start         starts it now in its own tmux session, none while it runs
import { join } from 'node:path'
import { DOCS_SWEEP, docsDay, docsLook } from '../docsweep.ts'
import { docsWorld } from '../docsweepworld.mjs'
import { tmuxWorld } from '../tmux.mjs'
import { ageOf, folders, sayer } from '../world.mjs'

export const USAGE = {
  args: 'begin | drift <page> <old> <new> <vX.Y.Z> | picture <page> <picture> <vX.Y.Z> | queue [--unfinished] | run [--now] | start',
  help: `the daily docs sweep's record (state/docsweep.json), its queue item and its tmux session (the maintainer, 2026-10-13: "dont forget a docs sweep periodically\n` +
    `to keep everything up to date, images docs etc"). begin: the sweep starts; prints the releases it reads. drift, picture: the session found a page\n` +
    'or a picture that shows an old look. queue: after the session, one docs item through queue-add; --unfinished: the session did not end READY.\n' +
    'run [--now]: runs the sweep session in this process. start: starts it now in its own tmux session, none while it runs.',
}

const f = folders()
const WRONG = `usage: run-queue.sh docsweep ${USAGE.args}`

export async function main(args) {
  const [how = ''] = args
  if (how === 'run' && (args.length === 1 || (args.length === 2 && args[1] === '--now'))) {
    await docsDay(docsWorld(f), args[1] === '--now')
  } else if (how === 'start' && args.length === 1) {
    const started = docsLook({
      t: f.t,
      ...tmuxWorld,
      say: sayer(f),
      sweptAgo: () => ageOf(join(f.s, '.docswept')),
      held: () => false,
    }, true)
    console.log(started ? `started ${DOCS_SWEEP}` : `${DOCS_SWEEP} is already running`)
  } else {
    console.error(WRONG)
    return 1
  }
  return 0
}
