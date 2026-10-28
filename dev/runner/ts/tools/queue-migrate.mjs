// run-queue.sh queue-migrate <tools|app|bugs|tests>: the queue moves into dev/queue/<lane>/, once (the maintainer,
// 2026-10-21: "queue as a folder, ok"). Every item of the file's section as main has it on GitHub, with the lane's
// inbox put on it first (the removals taken out, the new items in), becomes one pair <slug>.json + items/<slug>.md: its words
// unchanged, the number before its title dropped. An inbox item with no Queued line
// gets one from its file's time. The counts before and after go in queue.log; a count that does not match removes the
// files made and exits 1: nothing moved. The inbox files used go to <inbox>/done/. An item whose title is in the folder
// already is not written twice. Nothing left to move: "already moved", exit 0. Else it prints "moved <N>".
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { isRefused } from '../../../devboard/hooks/reader/item.ts'
import * as queuedir from '../queuedir.mjs'
import { MARK, numbered, QUEUED, read, readable, unbulleted } from '../queuefile.ts'
import { folders } from '../world.mjs'

const f = folders()
const noStop = (s) => s.replace(/\.+$/, '')

const LANES = {
  tools: { dir: () => f.t, file: './work.md', section: 'queue', inbox: () => join(f.t, 'inbox', 'tools'),
    marker: 'migrated-tools.txt', noun: "the tools' queue" },
  app: { dir: () => f.repo, file: 'WORK.md', section: 'queue', inbox: () => join(f.t, 'inbox'),
    marker: 'migrated-app.txt', noun: "the app's queue" },
  bugs: { dir: () => f.repo, file: 'WORK.md', section: 'bugs', inbox: () => join(f.t, 'inbox', 'bugs'),
    marker: 'migrated-bugs.txt', noun: "the bugs' queue" },
  tests: { dir: () => f.repo, file: 'dev/tests-work.md', section: 'queue', inbox: () => join(f.t, 'inbox', 'tests'),
    marker: 'migrated-tests.txt', noun: "the tests' queue" },
}

// The inbox's files that match <test>, by name (no dot file, as a glob)
function inbox(test, lane = 'tools') {
  const dir = LANES[lane].inbox()
  try {
    return readdirSync(dir).filter((n) => !n.startsWith('.') && test(n)).sort().map((n) => join(dir, n))
  } catch {
    return []
  }
}
const inboxFiles = (lane = 'tools') => inbox((n) => n.endsWith('.item'), lane)
const removalFiles = (lane = 'tools') => inbox((n) => n.startsWith('remove-') && n.endsWith('.txt'), lane)

// work file as main has it on GitHub, '' when git has none
const workText = (lane = 'tools') => {
  const c = LANES[lane]
  return spawnSync(process.env.GIT ?? '/usr/bin/git', ['-C', c.dir(), 'show', `origin/main:${c.file}`], { encoding: 'utf8' }).stdout ?? ''
}

// The Queue's items as texts: the number before the title dropped, the rest as written
function queueTexts(text, lane = 'tools') {
  const section = LANES[lane].section
  if (!text.includes(MARK[section])) return []
  const blocks = read(numbered(text, section).text, section).items   // an item written as a bullet is read too
  return blocks.filter((b) => readable(b)).map((b) => b.join('\n').trim().replace(/^\d+\. /, ''))
}

// An inbox item with its Queued: line (from the file's time when it has none)
function stamped(path, text) {
  if (QUEUED.test(text)) return text
  return text.replace(/\n+$/, '') + `\nQueued: ${ymdhm(new Date(statSync(path).mtimeMs))}`
}

// The inbox's .item files' texts, in file-name order, a "- " before the title dropped
const inboxItems = (lane = 'tools') => inboxFiles(lane).map((path) => stamped(path, unbulleted(readFileSync(path, 'utf8').trim())))

// The title starts the inbox's remove-*.txt files name
const removals = (lane = 'tools') => removalFiles(lane).map((p) => readFileSync(p, 'utf8').trim().split(/\r?\n/)[0] ?? '')
  .filter((l) => l !== '').map((l) => noStop(l.trim()))

// The texts to write: the Queue's items (not again once the marker says they were) and the inbox's, the removed ones and
// those in the folder already out
function planned(text, lane = 'tools') {
  const gone = removals(lane)
  const have = queuedir.items(lane).map((i) => noStop(queuedir.titleOf(i.text)))
  const again = existsSync(join(queuedir.ROOT, LANES[lane].marker))   // moved before: the file's Queue only waits to go
  const texts = [...(again ? [] : queueTexts(text, lane)), ...inboxItems(lane)]
  return texts.filter((t) => !gone.some((g) => queuedir.titleOf(t).startsWith(g)) &&
    !have.includes(noStop(queuedir.titleOf(t))))
}

// [the files written, the count planned]. The files are taken back when they are not as many as planned. <add>: the
// queue folder's (a test's own loses one)
export function migrate(text, add = queuedir.add, lane = 'tools') {
  const texts = planned(text, lane)
  const total = () => queuedir.items(lane).length + queuedir.itemsIn(join(queuedir.ROOT, 'later', lane)).length   // later/ too
  const before = total()
  const written = texts.map((t) => add(lane, queuedir.slug(queuedir.titleOf(t)), t)).filter((id) => !isRefused(id))   // a refused one is not written
  const noun = LANES[lane].noun
  queuedir.say(`migration of ${noun}: ${texts.length} planned, ${written.length} written`)
  if (total() !== before + texts.length) {
    for (const id of written) {                     // the pairs it wrote, taken back (an .md whose JSON is gone too)
      queuedir.discard(lane, id)
      rmSync(join(queuedir.ROOT, 'items', id + '.md'), { force: true })
    }
    queuedir.say(`migration of ${noun}: the counts differ: nothing moved`)
    return [[], texts.length]
  }
  return [written, texts.length]
}

// The folder's items a remove-*.txt file names (its title start), cut with the reason: a removal drops what is in the
// folder already, not only what would come in. The titles dropped
function dropRemoved(lane = 'tools') {
  const dropped = []
  for (const g of removals(lane)) {
    const name = queuedir.items(lane).find((i) => noStop(queuedir.titleOf(i.text)).startsWith(g))?.name
    if (!name) continue
    dropped.push(name)
    queuedir.drop(lane, name, 'removed by its remove file in the inbox')
  }
  return dropped
}

// The inbox files used, to <inbox>/done/
function moveInbox(lane = 'tools') {
  const dir = LANES[lane].inbox()
  const files = [...inboxFiles(lane), ...removalFiles(lane)]
  if (!files.length) return
  mkdirSync(join(dir, 'done'), { recursive: true })
  for (const path of files) renameSync(path, join(dir, 'done', path.slice(dir.length + 1)))
}

export function main(args) {
  const lane = args[0]
  if (args.length !== 1 || !Object.hasOwn(LANES, lane)) {
    console.error('usage: run-queue.sh queue-migrate <tools|app|bugs|tests>   the lane\'s queue into ' +
      'dev/queue/<lane>/, once')
    return 1
  }
  const config = LANES[lane]
  if (!queuedir.ensure()) {
    console.error('queue-migrate: the queue folder is not there (see queue.log)')
    return 1
  }
  queuedir.sync()                                   // the branch as origin has it: another Mac may have moved it
  const text = workText(lane)
  if (!text.includes(MARK[config.section]) && !inboxFiles(lane).length && !removalFiles(lane).length) {
    console.log('already moved')
    return 0
  }
  const said = queuedir.locked(() => {              // the runner's sync waits: no half-made folder is committed
    dropRemoved(lane)
    const [written, count] = migrate(text, queuedir.add, lane)
    if (!written.length && count) return `queue-migrate: ${count} items planned, the folder did not match: nothing moved`
    moveInbox(lane)
    writeFileSync(join(queuedir.ROOT, config.marker),
      `The ${lane} queue moved into dev/queue/${lane}/.\n`)
    queuedir.save(`migrated: ${written.length} items from ${config.file} and ${lane} inbox`)
    return `moved ${written.length}`
  })
  if (!said.startsWith('moved ')) {
    console.error(said)
    return 1
  }
  console.log(said)
  return 0
}
