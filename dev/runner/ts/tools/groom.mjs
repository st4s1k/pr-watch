// run-queue.sh groom: the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the
// queue"), in the one order of every list (devboard/hooks/reader/order.ts; the moves, the place, the turns:
// runner/ts/groomsort.ts); the runner sorts with it, queue-add places a new item with it, and the groom session drops
// and asks through it.
//
//   groom turn <folder> <queue|bugs> <title>   a runner started that item: its list's turn moves on past it (not
//                                          for a pinned, placed-last or 3-day item); the queue folder's items are the
//                                          list, its name the turn's key
//   groom begin <queues|tools>             a groom session starts (after an item is added): that scope's part of
//                                          state/groom.json afresh, the other scope's kept. queues: queue and bugs;
//                                          tools: tools
//   groom drop <list> <title start> <why>  that session drops an item it proved shipped or duplicated: its file on
//                                          `queue`, to later/ when it has a Valuable line, else deleted (git keeps
//                                          it); shipped, done or replaced leaves outright
//   groom ask <list> <title start> <why>   one it could not prove: a question for the maintainer, on the dev board
//   groom summary <queues|tools>           what that scope's session did, in one line for queue.log
//   groom sweep                          the model sweep, when prw-dev run groom-check says one is due (the watchdog starts it)
//   groom <queues|tools>                   the groom session for what is wanted (runner/ts/groom.ts; nothing wanted:
//                                          none)
//
// state/groom.json: {"at": ISO, "dropped": [{list, title, why, to}], "asks": [{list, title, why}]}; to (the tools' queue
// only): "later", "deleted" or "left".
// state/queue-turns.json: {"app": 0, "bugs": 0, "tests": 0, "tools": 0}: each list's next slot of the six
// (S S S M M L).
import { existsSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { isoSeconds } from '../../../devboard/hooks/reader/clock.ts'
import { isRefused } from '../../../devboard/hooks/reader/item.ts'
import { idOf, keyed, LANE_IDS, RUNNERS } from '../../../devboard/hooks/reader/lanetable.ts'
import { EMPTY, EMPTY_TURNS, LISTS, SCOPES, summary, turnKey, turnPast } from '../groomsort.ts'
import { pyRepr } from '../pyform.ts'
import * as queuedir from '../queuedir.mjs'
import { append, load, save, update } from '../records.mjs'
import { chop, folders } from '../world.mjs'

export const USAGE = {
  args: `turn <folder> <queue|bugs> <title> | begin <queues|tools> | drop <${LISTS.join('|')}> <title start> <why> | ` +
    `ask <${LISTS.join('|')}> <title start> <why> | summary <queues|tools> | sweep | <queues|tools>`,
  help: 'the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the queue"). turn: a runner started that item, its\n' +
    "list's turn moves on. begin, <queues|tools>: a groom session starts, or runs. drop: it drops an item it proved shipped or there twice. ask: a question\n" +
    'for the maintainer on the board. summary: what the session did, in one line for state/queue.log.',
}

const f = folders()

// Where it reads and writes: the tests point these at their temp folders
export const at = {
  record: join(f.s, 'groom.json'),
  turns: join(f.s, 'queue-turns.json'),
  queue: queuedir,                                  // the tools' queue folder (find, titleIn, drop, save, locked)
  now: () => new Date(),
}

// The record of state/queue-turns.json; started afresh, and said once in queue.log, when it is not there
export function turns() {
  const record = load(at.turns, null)
  if (record !== null) return record
  save(at.turns, EMPTY_TURNS)
  process.stderr.write('queue turns: no state/queue-turns.json, starting at the first S\n')
  return structuredClone(EMPTY_TURNS)
}

// The list's turn moved on past <title>, an item a runner started: each item of its size before it took a slot too.
// No change for a pinned, placed-last or 3-day item, or one not in the list
export function turn(path, lane, title) {
  const blocks = queuedir.itemsIn(path).map((i) => i.text.trim().split('\n'))
  const key = turnKey(basename(path), lane)
  const from = Number(keyed(turns(), key) ?? 0) || 0
  const next = turnPast(blocks, from, title, at.now())
  if (next !== null) update(at.turns, EMPTY_TURNS, (r) => {
    const to = existsSync(join(dirname(at.turns), LANE_IDS)) ? idOf(key) : key   // the id once the ids are taken
    for (const name of [key, idOf(key)]) if (name !== to) delete r[name]
    r[to] = next
  })
}

const FOLDER_LANE = Object.fromEntries(RUNNERS.map((r) => [r.state, r.folder]))

// The full title of the item of <lane> whose title starts so; null when none does
export function find(lane, start) {
  const fl = FOLDER_LANE[lane]
  const name = fl ? at.queue.find(fl, start) : null
  return name ? at.queue.titleIn(fl, name) : null
}

const note = (kind, lane, title, why, to) => append(at.record, EMPTY, kind, { list: lane, title: chop(title, '.'), why, ...(to && { to }) })

// That session drops an item it proved shipped or duplicated, or cut; false (said) when no item starts so, or the move was
// refused (an item git never saw is kept)
export function drop(lane, start, why) {
  const title = find(lane, start)
  if (!title) {
    console.error(`groom drop: no item of ${lane} starts with ${pyRepr(start)}`)
    return false
  }
  const fl = FOLDER_LANE[lane]                      // to later/ if valuable, else deleted (git keeps it); shipped etc. leaves
  process.env.QUEUE_BY = 'the groom'                // the move's queue.log line says who
  const went = at.queue.locked(() => {
    const moved = at.queue.drop(fl, at.queue.find(fl, start), why)
    if (!isRefused(moved)) at.queue.save(`dropped: ${title}`)
    return moved
  })
  if (isRefused(went)) {
    console.error(`groom drop: ${went.refused}`)
    at.queue.notQueued(`queue move: ${went.refused}`)
    return false
  }
  note('dropped', lane, title, why, went.to)
  console.log(`dropped from ${lane}: ${title}`)
  return true
}

// The record afresh for <scope>'s lists: the other scope's entries stay (its session may be running)
export function begin(scope) {
  update(at.record, EMPTY, (r) => {                 // under the records lock: the other scope's session may write
    r.at = isoSeconds(at.now())
    for (const kind of ['dropped', 'asks']) r[kind] = (r[kind] ?? []).filter((x) => x.by === 'check' || !SCOPES[scope].includes(x.list))   // the code check's asks stay
  })
}

export const summaryOf = (scope) => summary(load(at.record, EMPTY), scope)

const WRONG = `usage: run-queue.sh groom ${USAGE.args}`

export async function main(args) {
  const [how, ...rest] = args
  const scope = (s) => Object.hasOwn(SCOPES, s)
  if (how === 'turn' && rest.length === 3 && RUNNERS.some((r) => r.state === rest[1])) {
    turn(...rest)
  } else if (how === 'begin' && rest.length === 1 && scope(rest[0])) {
    begin(rest[0])
  } else if (how === 'drop' && rest.length === 3 && LISTS.includes(rest[0])) {
    return drop(...rest) ? 0 : 1
  } else if (how === 'ask' && rest.length === 3 && LISTS.includes(rest[0])) {
    note('asks', rest[0], find(rest[0], rest[1]) ?? rest[1], rest[2])
  } else if (how === 'summary' && rest.length === 1 && scope(rest[0])) {
    console.log(summaryOf(rest[0]))
  } else if (how === 'sweep' && !rest.length) {     // the model sweep, when the Rust code check says one is due (the watchdog starts this)
    const { sweepOn } = await import('../groom.ts')
    const { groomWorld } = await import('../groomworld.mjs')
    await sweepOn(groomWorld(f, 'queues'))
  } else if (scope(how) && !rest.length) {          // the groom session (it was the runner's part groom)
    const { groomOn } = await import('../groom.ts')
    const { groomWorld } = await import('../groomworld.mjs')
    await groomOn(groomWorld(f, how), '', [])
  } else {
    console.error(WRONG)
    return 2
  }
  return 0
}
