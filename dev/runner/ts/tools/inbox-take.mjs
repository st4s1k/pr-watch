// run-queue.sh inbox-take <app|bugs|tests>: the lane's inbox into dev/queue/<lane>/ (the maintainer, 2026-10-21: "queue
// as a folder, ok"). Each .item file becomes one pair <slug>.json + items/<slug>.md, its words unchanged; one with no
// Queued line gets one from its file's time. The inbox files used go to <inbox>/done/. The counts go in queue.log; a count that does not match removes
// the files made and exits 1: nothing taken. An item whose title is in the folder already is not written twice.
// Prints "took <N>", or "nothing to take" (exit 0) when the inbox has no file.
import { mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { isRefused } from '../../../devboard/hooks/reader/item.ts'
import * as queuedir from '../queuedir.mjs'
import { QUEUED, unbulleted, unreadable } from '../queuefile.ts'
import { hand } from '../rusttool.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '<app|bugs|tests>',
  help: `the lane's inbox into dev/queue/<lane>/ (the maintainer, 2026-10-21: "queue as a folder, ok"). Each .item file becomes one pair,\n` +
    `its words unchanged; used files go to <inbox>/done/. Prints "took <N>", or "nothing to take".`,
}

const f = folders()
function stripEnd(s, ch) { // s without the ch characters at its end
  let n = s.length
  while (n > 0 && s[n - 1] === ch) n--
  return s.slice(0, n)
}
const noStop = (s) => stripEnd(s, '.')

const LANES = {
  app: { inbox: () => join(f.t, 'inbox'), noun: "the app's queue" },
  bugs: { inbox: () => join(f.t, 'inbox', 'bugs'), noun: "the bugs' queue" },
  tests: { inbox: () => join(f.t, 'inbox', 'tests'), noun: "the tests' queue" },
  refactor: { inbox: () => join(f.t, 'inbox', 'refactor'), noun: 'the Refactor queue' },
}

// The inbox's files that match <test>, by name (no dot file, as a glob)
function inbox(test, lane) {
  const dir = LANES[lane].inbox()
  try {
    return readdirSync(dir).filter((n) => !n.startsWith('.') && test(n)).sort().map((n) => join(dir, n))
  } catch {
    return []
  }
}
const inboxFiles = (lane) => inbox((n) => n.endsWith('.item'), lane)

// An inbox item with its Queued: line (from the file's time when it has none)
function stamped(path, text) {
  if (QUEUED.test(text)) return text
  return stripEnd(text, '\n') + `\nQueued: ${ymdhm(new Date(statSync(path).mtimeMs))}`
}

// The inbox's .item files' texts, in file-name order, a "- " before the title dropped. A file that cannot be an item (no
// bold title first) moves to done/<name>.failed with one queue.log line, so it never blocks the others
function inboxItems(lane) {
  const texts = []
  for (const path of inboxFiles(lane)) {
    const text = unbulleted(readFileSync(path, 'utf8').trim())
    const why = unreadable(text)
    if (!why) {
      texts.push(stamped(path, text))
      continue
    }
    const dir = LANES[lane].inbox()
    mkdirSync(join(dir, 'done'), { recursive: true })
    renameSync(path, join(dir, 'done', `${path.slice(dir.length + 1)}.failed`))
    queuedir.say(`not queued: ${path.slice(dir.length + 1)}: ${why}`)
  }
  return texts
}

// The texts to write: the inbox's, those in the folder already out
function planned(lane) {
  const have = queuedir.items(lane).map((i) => noStop(queuedir.titleOf(i.text)))
  return inboxItems(lane).filter((t) => !have.includes(noStop(queuedir.titleOf(t))))
}

// [the files written, the count planned]. The files are taken back when they are not as many as planned. <add>: the
// queue folder's (a test's own loses one)
export function take(add = queuedir.add, lane = 'app') {
  const texts = planned(lane)
  const total = () => queuedir.items(lane).length + queuedir.itemsIn(join(queuedir.ROOT, 'later', lane)).length   // later/ too
  const before = total()
  const written = texts.map((t) => add(lane, queuedir.slug(queuedir.titleOf(t)), t)).filter((id) => !isRefused(id))   // a refused one is not written
  const noun = LANES[lane].noun
  queuedir.say(`inbox of ${noun}: ${texts.length} planned, ${written.length} written`)
  if (total() !== before + texts.length) {
    for (const id of written) {                     // the pairs it wrote, taken back (an .md whose JSON is gone too)
      queuedir.discard(lane, id)
      rmSync(join(queuedir.ROOT, 'items', id + '.md'), { force: true })
    }
    queuedir.say(`inbox of ${noun}: the counts differ: nothing taken`)
    return [[], texts.length]
  }
  return [written, texts.length]
}

// The inbox files used, to <inbox>/done/
function moveInbox(lane) {
  const dir = LANES[lane].inbox()
  const files = inboxFiles(lane)
  if (!files.length) return
  mkdirSync(join(dir, 'done'), { recursive: true })
  for (const path of files) renameSync(path, join(dir, 'done', path.slice(dir.length + 1)))
}

export function main(args) {
  const lane = args[0]
  if (args.length !== 1 || !Object.hasOwn(LANES, lane)) {
    console.error(`usage: run-queue.sh inbox-take ${USAGE.args}`)
    return 1
  }
  if (!queuedir.ensure()) {
    console.error('inbox-take: the queue folder is not there (see queue.log)')
    return 1
  }
  hand('queuedir', ['sync'], dirname(queuedir.ROOT))                                // the branch as origin has it: another Mac may have moved it
  if (!inboxFiles(lane).length) {
    console.log('nothing to take')
    return 0
  }
  const said = queuedir.locked(() => {              // the runner's sync waits: no half-made folder is committed
    const [written, count] = take(queuedir.add, lane)
    if (!written.length && count) return `inbox-take: ${count} items planned, the folder did not match: nothing taken`
    moveInbox(lane)
    queuedir.save(`inbox: ${written.length} items from the ${lane} inbox`)
    return `took ${written.length}`
  })
  if (!said.startsWith('took ')) {
    console.error(said)
    return 1
  }
  console.log(said)
  return 0
}
