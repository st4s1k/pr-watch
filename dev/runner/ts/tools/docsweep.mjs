// run-queue.sh docsweep: the daily docs sweep's record and its queue item (the maintainer, 2026-10-13: "dont forget a
// docs sweep periodically to keep everything up to date, images docs etc"; the session itself: runner/ts/docsweep.ts;
// the item's text: runner/ts/docsitem.ts).
//
//   docsweep begin                                  the sweep starts: state/docsweep.json afresh; prints {"from": the
//                                                   newest release the last finished sweep saw, "upto": the newest
//                                                   now} ('' none); after one that did not finish, its "from" again
//   docsweep drift <page> <old> <new> <vX.Y.Z>      the session found a page that no longer matches the app: it still
//                                                   says <old>; it is <new> since that release
//   docsweep picture <page> <picture> <vX.Y.Z>      a picture on <page> that shows an old look (both from the repo root)
//   docsweep queue [--unfinished]                   after the session: one docs item ("Docs sweep: <pages>.", S, M
//                                                   over 4 pages), a bullet per page with its drifts and its pictures
//                                                   to re-shoot in it, through queue-add. A page under dev/ is queued
//                                                   only when DEV_PAGES names it, in the tools lane (the maintainer,
//                                                   2026-10-27), its own item. A page a waiting sweep item
//                                                   names (the queue folder, parked items, the inbox) is left; when
//                                                   a sweep item waits in the queue or the inbox, the new
//                                                   pages fold into it: it goes out (its file deleted) and the one
//                                                   new item holds both, every Confirmed line kept.
//                                                   --unfinished: the session did not end READY, so the next sweep
//                                                   starts from this one's "from". Prints what it did, in one line for
//                                                   queue.log
//
// Pages and pictures are read as they are on PR Watch's origin/main. It changes no page itself. state/docsweep.json:
// {"at": ISO, "from", "upto", "finished", "drifts": [{page, old, new, version}], "pictures": [{page, picture,
// version}], "queued": [page], "waiting": [page], "failed": [{page, why}]}.
import { spawnSync } from 'node:child_process'
import { mkdirSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import { dirname, isAbsolute, join, normalize, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { isoSeconds, ymd } from '../../../devboard/hooks/reader/clock.ts'
import { bullets, isSweep, item, laneOf, pictureLinks, pngSize, stillQueued, summary, swept, sweepPages } from '../docsitem.ts'
import { DOCS_SWEEP, docsDay, docsLook } from '../docsweep.ts'
import { docsWorld } from '../docsweepworld.mjs'
import { deletePair, filesIn } from '../item.mjs'
import { titleOf } from '../queuedir.ts'
import { append, load as loadRecord, save } from '../records.mjs'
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
const RECORD = join(f.s, 'docsweep.json')
const EMPTY = { drifts: [], pictures: [] }
const INBOX = join(f.t, 'inbox')
const SESSIONS = join(f.t, 'sessions')
const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

const load = () => loadRecord(RECORD, EMPTY)

// The bytes of <path> on PR Watch's origin/main (the clone's own file when git has none there); null: no file
function onMain(path) {
  const shown = spawnSync('git', ['-C', f.repo, 'show', `origin/main:${path}`], { maxBuffer: 256 * 1024 * 1024 })
  if (shown.status === 0) return shown.stdout
  try {
    return readFileSync(join(f.repo, path))
  } catch {
    return null
  }
}

// The newest release tag on PR Watch's main ('' when the clone has none)
function newestRelease() {
  for (const ref of ['origin/main', 'HEAD']) {
    const r = spawnSync('git', ['-C', f.repo, 'describe', '--tags', '--abbrev=0', ref], { encoding: 'utf8' })
    if (r.status === 0) return r.stdout.trim()
  }
  return ''
}

function begin() {
  const last = load()
  const from = (last.finished ? last.upto : last.from) ?? ''
  const upto = newestRelease()
  save(RECORD, { at: isoSeconds(new Date()), from, upto, finished: false, drifts: [], pictures: [], queued: [],
    waiting: [], failed: [] })
  console.log(`{"from": ${JSON.stringify(from)}, "upto": ${JSON.stringify(upto)}}`)   // as Python's json.dumps
}

// A path the way Python's normpath writes it: no ./, no trailing slash
const normpath = (path) => normalize(path).replace(/(.)\/+$/, '$1')

// A page or picture from the repo root, as the session may have written it: ./README.md, /<repo>/README.md
const tidy = (path) => normpath(isAbsolute(path) ? relative(f.repo, path) || '.' : path)

// The pictures <page> shows that are files on main, from the repo root, in the order it shows them
function picturesOn(page) {
  const text = new TextDecoder().decode(onMain(page) ?? new Uint8Array())
  const found = []
  for (const link of pictureLinks(text)) {
    const path = normpath(join(dirname(page), link))
    if (!found.includes(path) && onMain(path) !== null) found.push(path)
  }
  return found
}

const sizeOf = (picture) => pngSize(onMain(picture) ?? new Uint8Array())

// [{ title, text, path }] of the .item files in an inbox folder (path: the file)
function itemsIn(dir) {
  try {
    return readdirSync(dir).filter((n) => n.endsWith('.item') && !n.startsWith('.')).sort().map((n) => {
      const body = readFileSync(join(dir, n), 'utf8')
      return { title: titleOf(body), text: body, path: join(dir, n) }
    })
  } catch {
    return []
  }
}

// The items in a queue folder (dev/queue/<lane>/ or its parked/<lane>/), the .item files and the pairs: itemsIn's shape, path
// the file's real one
const folderItems = (where) => filesIn(join(f.t, 'queue'), where)
  .map((i) => ({ title: titleOf(i.text), text: i.text, path: join(where, i.file) }))

// A lane's items asked: 'queue' (its queue folder; the app's also the inbox's pending files) and 'waiting' (the items
// parked for the maintainer, dev/queue/parked/<lane>/)
function waitingItems(lane, lists = ['queue', 'waiting']) {
  const queue = lists.includes('queue')
    ? [...folderItems(join(f.t, 'queue', lane)), ...(lane === 'app' ? itemsIn(INBOX) : [])] : []
  return [...queue, ...(lists.includes('waiting') ? folderItems(join(f.t, 'queue', 'parked', lane)) : [])]
}

// The docs-sweep item still in the lane's queue or the inbox (not parked), or null
const waitingSweep = (lane) => waitingItems(lane, ['queue']).find((i) => isSweep(i.title)) ?? null

// <text> queued in <lane>: '' when it went in, else why not
function put(text, lane) {
  const name = lane === 'app' ? 'docs-sweep' : `docs-sweep-${lane}`
  mkdirSync(SESSIONS, { recursive: true })
  const path = join(SESSIONS, name + '.item')
  writeFileSync(path, text)
  const r = spawnSync(process.execPath, ['--no-warnings', CLI, 'queue-add', name, path, '--force', '--lane', lane],
    { encoding: 'utf8', env: { ...process.env, QUEUE_NO_FOLD: '1' } })   // a runner's add asks no fold question
  if (r.status === 0) return ''
  return (r.stderr ?? '').trim().split('\n').filter(Boolean).at(-1) ?? `queue-add exit ${r.status}`
}

// The waiting sweep item <old> goes out, the new one holds it: its pair deleted, or its inbox file. What undoes it
function retire(old) {
  const queue = join(f.t, 'queue')
  if (old.path.endsWith('.json')) return deletePair(queue, relative(queue, old.path))   // a pair: both files, its undo
  unlinkSync(old.path)
  return () => writeFileSync(old.path, old.text)
}

// One item for the pages of <lane> that drifted: they go in <queued>, <waiting> or <failed>
function queueLane(lane, pages, record, day, { queued, waiting, failed }) {
  const drifts = record.drifts ?? []
  const named = record.pictures ?? []
  let titles = null
  const fresh = []                                   // [page, bullet lines] of this sweep
  for (const page of pages) {
    titles ??= waitingItems(lane).map((i) => i.title)
    if (stillQueued(page, titles)) {
      waiting.push(page)
      continue
    }
    const its = drifts.filter((d) => d.page === page)
    const pictures = []
    for (const p of [...named.filter((p) => p.page === page),
      ...(its.length ? picturesOn(page) : []).map((picture) => ({ page, picture, version: '' }))]) {
      if (!pictures.some((q) => q.picture === p.picture)) pictures.push(p)   // every picture of a page that drifted, once
    }
    fresh.push([page, bullets(page, its, pictures, sizeOf)])
  }
  if (!fresh.length) return
  const old = waitingSweep(lane)                     // one waits: this sweep's pages fold into it
  const { pages: kept, extra } = old ? sweepPages(old.text) : { pages: [], extra: [] }
  const undo = old ? retire(old) : null              // first: queue-add counts the place without the old item
  const why = put(item([...kept, ...fresh], day, extra), lane)
  if (why && undo) undo()                            // the new one did not go in: the old stays
  for (const [page] of fresh) {
    if (why) failed.push({ page, why })
    else queued.push(page)
  }
}

function queue(finished) {
  const record = load()
  const pages = [...new Set([...(record.drifts ?? []), ...(record.pictures ?? [])].map((e) => e.page))].filter(swept)
  const day = (record.at || ymd(new Date())).slice(0, 10)
  const done = { queued: [], waiting: [], failed: [] }
  for (const lane of new Set(pages.map(laneOf))) {
    queueLane(lane, pages.filter((p) => laneOf(p) === lane), record, day, done)
  }
  Object.assign(record, done, { finished })
  save(RECORD, record)
  console.log(summary(record))
}

const WRONG = `usage: run-queue.sh docsweep ${USAGE.args}`

export async function main(args) {
  const [how = ''] = args
  mkdirSync(f.s, { recursive: true })
  if (how === 'begin' && args.length === 1) begin()
  else if (how === 'drift' && args.length === 5) {
    const page = tidy(args[1])
    append(RECORD, EMPTY, 'drifts', { page, old: args[2], new: args[3], version: args[4] })
    console.log(`drift on ${page}`)
  } else if (how === 'picture' && args.length === 4) {
    const page = tidy(args[1])
    const picture = tidy(args[2])
    append(RECORD, EMPTY, 'pictures', { page, picture, version: args[3] })
    console.log(`picture to re-shoot on ${page}: ${picture}`)
  } else if (how === 'queue' && (args.length === 1 || (args.length === 2 && args[1] === '--unfinished'))) {
    queue(args.length === 1)
  } else if (how === 'run' && (args.length === 1 || (args.length === 2 && args[1] === '--now'))) {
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
