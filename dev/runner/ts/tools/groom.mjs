// run-queue.sh groom: the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the
// queue"), in the one order of every list (devboard/hooks/reader/order.ts; the moves, the place, the turns:
// runner/ts/groomsort.ts); the runner sorts with it, queue-add places a new item with it, and the groom session drops
// and asks through it.
//
//   groom sort <file> <list>...            sorts those lists of <file> in place: PR Watch's WORK.md (queue, bugs) at
//                                          every apply of a runner's inbox, the tests runner's tests-work.md (queue)
//                                          too. An item written as a bullet ("- **title** ...") is numbered first.
//                                          Prints each move, "<from> → <to> <title>", and each item numbered,
//                                          "numbered (it was a bullet): <title>"; each WORK.md item given its Queued
//                                          line from git, "stamped from git: <title>"; a line "turn <S|M|L>" (the next
//                                          turn) for each list that moved, and "waited 3 days: <title> goes next" once
//                                          for each item that crossed 3 days
//   groom turn <file|folder> <queue|bugs> <title>   a runner started that item: its list's turn moves on past it (not
//                                          for a pinned, placed-last or 3-day item); a folder (dev/queue/tools): its
//                                          .item files are the list, its name the turn's key
//   groom begin <queues|tools>             a groom session starts (after an item is added): that scope's part of
//                                          state/groom.json afresh, the other scope's kept. queues: queue, bugs and
//                                          waiting; tools: tools
//   groom drop <list> <title start> <why>  that session drops an item it proved shipped or duplicated: queue, bugs and
//                                          waiting (PR Watch's WORK.md) through the runners' inboxes, a
//                                          remove-groom-*.txt the runner applies at its next look (a name taken gets a
//                                          number; its second line "Why: <why>"); tools: its file on `queue`, to later/ when it
//                                          has a Valuable line, else deleted (git keeps it); shipped, done or replaced
//                                          leaves outright
//   groom ask <list> <title start> <why>   one it could not prove: a question for the maintainer, on the dev board
//   groom summary <queues|tools>           what that scope's session did, in one line for queue.log
//   groom <queues|tools>                   the groom session for what is wanted (runner/ts/groom.ts; nothing wanted:
//                                          none)
//
// state/groom.json: {"at": ISO, "dropped": [{list, title, why, to}], "asks": [{list, title, why}]}; to (the tools' queue
// only): "later", "deleted" or "left".
// state/queue-turns.json: {"queue": 0, "bugs": 0, "testfix": 0, "tools": 0, "said": ["<file>: <title>"]}: each list's
// next slot of the six (S S S M M L), and the 3-day items already said.
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, resolve } from 'node:path'
import { isoSeconds, ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { isRefused } from '../../../devboard/hooks/reader/item.ts'
import { jumps } from '../../../devboard/hooks/reader/order.ts'
import { EMPTY, EMPTY_TURNS, groomed, LISTS, nextSize, SCOPES, stamped, summary, turnKey, turnPast } from '../groomsort.ts'
import { pyRepr } from '../pyform.ts'
import * as queuedir from '../queuedir.mjs'
import { closing, MARK, numbered, read, readable, write } from '../queuefile.ts'
import { append, load, save, update, writeNew } from '../records.mjs'
import { slug } from '../records.ts'
import { folders } from '../world.mjs'

const f = folders()
const inbox = join(f.t, 'inbox')

// Where it reads and writes: the tests point these at their temp folders
export const at = {
  record: join(f.s, 'groom.json'),
  turns: join(f.s, 'queue-turns.json'),
  inbox: { queue: inbox, waiting: inbox, bugs: join(inbox, 'bugs'), testfix: join(inbox, 'tests') },
  repo: f.repo,
  queue: queuedir,                                  // the tools' queue folder (find, titleIn, drop, save, locked)
  now: () => new Date(),
}

const isDir = (path) => {
  try {
    return statSync(path).isDirectory()
  } catch {
    return false
  }
}

// The record of state/queue-turns.json; started afresh, and said once in queue.log, when it is not there
export function turns() {
  const record = load(at.turns, null)
  if (record !== null) return record
  save(at.turns, EMPTY_TURNS)
  process.stderr.write('queue turns: no state/queue-turns.json, starting at the first S\n')
  return structuredClone(EMPTY_TURNS)
}

// When <title> first came into the file at <path>, as "YYYY-MM-DD HH:MM" local time; null when git has no such commit
function firstSeen(path, title) {
  const ran = spawnSync('git', ['-C', dirname(resolve(path)), 'log', '--reverse', '-S' + title, '--format=%ct', '--',
    basename(path)], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
  const first = ran.status === 0 ? (ran.stdout ?? '').split('\n')[0] ?? '' : ''
  return first.trim() ? ymdhm(new Date(Number(first) * 1000)) : null   // git's seconds, in local time
}

// Each list numbered and in the rule's order; what it did, a line each: each item numbered, each move, the next turn of
// a list that moved, an item that crossed 3 days (said once)
export function sort(path, lanes) {
  let text = readFileSync(path, 'utf8')
  const said = []
  const waited = []
  const now = at.now()
  const record = turns()
  const file = basename(path)
  for (const lane of lanes) {
    if (!text.includes(MARK[lane])) continue
    const loose = numbered(text, lane)
    text = loose.text
    said.push(...loose.titles.map((t) => `numbered (it was a bullet): ${t}`))
    let { head, intro, items, tail } = read(text, lane)
    if (!['tools', 'testfix'].includes(turnKey(file, lane))) {   // PR Watch's WORK.md: an item with no Queued line,
      const [given, stamps] = stamped(items, (title) => firstSeen(path, title))   // its time from git (the other
      items = given                                 // files had all theirs)
      said.push(...stamps.map((t) => `stamped from git: ${t}`))
    }
    const trail = closing(items)                    // the blank lines that end the list stay at its end
    const turn = Number(record[turnKey(file, lane)] ?? 0) || 0
    waited.push(...jumps(items, now).map((i) => [`${file}/${lane}: `, readable(items[i])]))
    const [sorted, moves] = groomed(items, turn, now)
    said.push(...moves.map(([t, a, b]) => `${a} → ${b} ${t}`), ...(moves.length ? [`turn ${nextSize(sorted, turn, now)}`] : []))
    if (sorted.length) sorted.at(-1).push(...trail)
    text = write(head, intro, sorted, tail, lane)
  }
  const mine = lanes.map((lane) => `${file}/${lane}: `)
  const isMine = (x) => mine.some((m) => x.startsWith(m))
  const mineNow = waited.map(([prefix, t]) => prefix + t)
  const told = (record.said ?? []).filter(isMine)   // these lists' 3-day items said before
  if (said.length) writeFileSync(path, text)        // nothing said: the file as it was (the runner commits what it says)
  if (JSON.stringify(told) !== JSON.stringify(mineNow)) {   // one that left the list is forgotten, one new is kept
    update(at.turns, EMPTY_TURNS, (r) => {
      r.said = [...(r.said ?? []).filter((x) => !isMine(x)), ...mineNow]
    })
  }
  return [...said, ...waited.filter(([prefix, t]) => !told.includes(prefix + t)).map(([, t]) => `waited 3 days: ${t} goes next`)]
}

// The list's turn moved on past <title>, an item a runner started: each item of its size before it took a slot too.
// No change for a pinned, placed-last or 3-day item, or one not in the list
export function turn(path, lane, title) {
  const blocks = isDir(path)
    ? queuedir.itemsIn(path).map((i) => i.text.trim().split('\n'))
    : read(readFileSync(path, 'utf8'), lane).items
  const key = turnKey(basename(path), lane)
  const from = Number(turns()[key] ?? 0) || 0
  const next = turnPast(blocks, from, title, at.now())
  if (next !== null) update(at.turns, EMPTY_TURNS, (r) => { r[key] = next })
}

// Where <lane> is, on origin/main: PR Watch's WORK.md (the tools' queue is a folder: queuedir.items)
export const textOf = () => spawnSync('git', ['-C', at.repo, 'show', 'origin/main:WORK.md'], { encoding: 'utf8',
  maxBuffer: 64 * 1024 * 1024 }).stdout ?? ''

const FOLDER_LANE = { queue: 'app', bugs: 'bugs', testfix: 'tests', tools: 'tools' }
const inFolder = (lane) => {
  const fl = FOLDER_LANE[lane]
  return fl === 'tools' || (!!fl && (existsSync(join(queuedir.ROOT, `migrated-${fl}.txt`)) || existsSync(join(queuedir.ROOT, fl))))
}

// The full title of the item of <lane> whose title starts so; null when none does
export function find(lane, start, text = null) {
  if (text === null && inFolder(lane)) {
    const fl = FOLDER_LANE[lane]
    const name = at.queue.find(fl, start)
    return name ? at.queue.titleIn(fl, name) : null
  }
  text ??= textOf()
  if (!text.includes(MARK[lane])) return null
  const want = start.replace(/\.+$/, '')
  return read(text, lane).items.map(readable).find((t) => t && t.startsWith(want)) ?? null
}

// Writes remove-groom-<the title's first 40 letters>.txt in <folder>, its line the title, then "Why: <why>" (dropped
// or duplicate parked as cut; shipped, done or replaced leaves outright). A name already taken gets a number (-2, -3 …): a
// drop never writes over a removal still waiting (2026-10-08: two Bugs titles alike for 40 letters, the second drop
// wrote over the first). The same title already waiting: that file is kept, no other
export function removal(folder, title, why = '') {
  const stem = `remove-groom-${slug(title)}`
  const line = title.replace(/\.+$/, '')
  let names = []
  try {
    names = readdirSync(folder).filter((n) => n.startsWith(stem) && n.endsWith('.txt')).sort()
  } catch {}                                        // no folder yet: no removal waits
  for (const name of names) {                       // the same title waits, any number: kept
    if (readFileSync(join(folder, name), 'utf8').split('\n')[0] === line) return join(folder, name)
  }
  return writeNew(folder, stem, '.txt', line + '\n' + (why ? `Why: ${why}\n` : ''))
}

const note = (kind, lane, title, why, to) => append(at.record, EMPTY, kind, { list: lane, title: title.replace(/\.+$/, ''), why, ...(to && { to }) })

// That session drops an item it proved shipped or duplicated, or cut; false (said) when no item starts so, or the move was
// refused (an item git never saw is kept)
export function drop(lane, start, why) {
  const title = find(lane, start)
  if (!title) {
    console.error(`groom drop: no item of ${lane} starts with ${pyRepr(start)}`)
    return false
  }
  let to
  if (inFolder(lane)) {                             // to later/ if valuable, else deleted (git keeps it); shipped etc. leaves
    const fl = FOLDER_LANE[lane]
    process.env.QUEUE_BY = 'the groom'              // the move's queue.log line says who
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
    to = went.to
  } else removal(at.inbox[lane], title, why)        // each runner applies it: parked as cut if dropped, leaves if shipped
  note('dropped', lane, title, why, to)
  console.log(`dropped from ${lane}: ${title}`)
  return true
}

// The record afresh for <scope>'s lists: the other scope's entries stay (its session may be running)
export function begin(scope) {
  update(at.record, EMPTY, (r) => {                 // under the records lock: the other scope's session may write
    r.at = isoSeconds(at.now())
    for (const kind of ['dropped', 'asks']) r[kind] = (r[kind] ?? []).filter((x) => !SCOPES[scope].includes(x.list))
  })
}

export const summaryOf = (scope) => summary(load(at.record, EMPTY), scope)

const USAGE = `usage: run-queue.sh groom sort <file> <queue|bugs>...
       run-queue.sh groom turn <file|folder> <queue|bugs> <title>
       run-queue.sh groom begin <queues|tools>
       run-queue.sh groom drop <${LISTS.join('|')}> <title start> <why>
       run-queue.sh groom ask <${LISTS.join('|')}> <title start> <why>
       run-queue.sh groom summary <queues|tools>
       run-queue.sh groom <queues|tools>`

export async function main(args) {
  const [how, ...rest] = args
  const scope = (s) => Object.hasOwn(SCOPES, s)
  if (how === 'sort' && rest.length >= 2 && rest.slice(1).every((l) => l === 'queue' || l === 'bugs')) {
    for (const line of sort(rest[0], rest.slice(1))) console.log(line)
  } else if (how === 'turn' && rest.length === 3 && ['queue', 'bugs'].includes(rest[1])) {
    turn(...rest)
  } else if (how === 'begin' && rest.length === 1 && scope(rest[0])) {
    begin(rest[0])
  } else if (how === 'drop' && rest.length === 3 && LISTS.includes(rest[0])) {
    return drop(...rest) ? 0 : 1
  } else if (how === 'ask' && rest.length === 3 && LISTS.includes(rest[0])) {
    note('asks', rest[0], find(rest[0], rest[1]) ?? rest[1], rest[2])
  } else if (how === 'summary' && rest.length === 1 && scope(rest[0])) {
    console.log(summaryOf(rest[0]))
  } else if (scope(how) && !rest.length) {          // the groom session (it was the runner's part groom)
    const { groomOn } = await import('../groom.ts')
    const { groomWorld } = await import('../groomworld.mjs')
    await groomOn(groomWorld(f, how), '', [])
  } else {
    console.error(USAGE)
    return 2
  }
  return 0
}
