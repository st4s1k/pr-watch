// run-queue.sh groom: the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the
// queue"). The list verbs (turn, begin, drop, move, words, summary) run in Rust: board-window/src/cmds/groom.rs, which
// cli.mjs hands them to (rusttool.mjs). This file keeps the two that run a session, until parts 5 and 6:
//
//   groom sweep                          the model sweep, when prw-dev run groom-check says one is due (the watchdog starts it)
//   groom <queues|tools>                   the groom session for what is wanted (runner/ts/groom.ts; nothing wanted:
//                                          none)
import { LISTS, SCOPES } from '../groomsort.ts'
import { folders } from '../world.mjs'

export const USAGE = {
  args: `turn <folder> <queue|bugs> <title> | begin <queues|tools|all> | drop <${LISTS.join('|')}> <title start> <why> | ` +
    `move <${LISTS.join('|')}> <title start> <queued|later> <why> | ` +
    `words <${LISTS.join('|')}> <title start> <file> | summary <queues|tools|all> | sweep | <queues|tools>`,
  help: 'the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the queue"). turn: a runner started that item, its\n' +
    "list's turn moves on. begin, <queues|tools>: a groom session starts, or runs. drop: it drops an item it proved shipped or there twice.\n" +
    'move: a later or parked item back to the queue, or a queued one to later. words: an item\'s text rewritten from\n' +
    'a file. summary: what the session did, in one line for state/queue.log.',
}

const f = folders()
const WRONG = `usage: run-queue.sh groom ${USAGE.args}`

export async function main(args) {
  const [how, ...rest] = args
  if (how === 'sweep' && !rest.length) {            // the model sweep, when the Rust code check says one is due (the watchdog starts this)
    const { sweepOn } = await import('../groom.ts')
    const { groomWorld } = await import('../groomworld.mjs')
    await sweepOn(groomWorld(f, 'all'))
  } else if (Object.hasOwn(SCOPES, how) && how !== 'all' && !rest.length) {   // the groom session (it was the runner's part groom)
    const { groomOn } = await import('../groom.ts')
    const { groomWorld } = await import('../groomworld.mjs')
    await groomOn(groomWorld(f, how), '', [])
  } else {
    console.error(WRONG)
    return 2
  }
  return 0
}
