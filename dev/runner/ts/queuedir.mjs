// The queue as a folder of item files, read and written for real (the maintainer, 2026-10-21: "queue as a folder, ok"):
// an item is a pair, dev/queue/<lane>/<id>.json and dev/queue/items/<id>.md (item.mjs), a finished one in
// dev/queue/done/<lane>/, a valuable one for later in dev/queue/later/<lane>/ (the maintainer, 2026-10-27: "do we need an
// archive after all for valuable items that don't belong in park?"). A cut one with a Valuable line goes to later/, any
// other is deleted; one that shipped, is done, passed on main, merged or replaced leaves outright. Every move is one
// queue.log line (what, from, to, why, by whom): git on `queue` keeps the text. The folder is the worktree of a branch of its own, `queue` (no shared
// history with main, ignored by main: dev/.gitignore), so adding an item moves main never: no release re-cuts or stops.
// One file per item: a push that lost rebases and goes again, no clash. Which file goes first: queuedir.ts. By hand:
// run-queue.sh queuedir (tools/queuedir.mjs).
// The queue folder's verbs run in Rust (board-window/src/cmds/queuedir.rs, `prw-dev run queuedir <verb>`, written for the
// maintainer's call and the runners'; cli.mjs hands every call over, rusttool.mjs): ensure, sync, done, fold, drop, remove, replace,
// replace-part, drop-part, park, parkinbox, retry, pin, unpark, later, move, queue-it; `run-queue.sh queuedir` says each form. Both
// write the one folder under the one lock state/queue-folder.lock.d. queue-add, unpark and inbox-take run in Rust too (cmds/queueadd.rs,
// unpark.rs, inboxtake.rs), and so do the groom's moves (cmds/groom.rs). This file keeps what node still uses until part 6: the reads
// (the build loops) and `add` (the tests' way to put an item in).
//
// A move changes the JSON's folder and field; the .md stays. An old .item file is not moved: it is refused. <name> is the item's id,
// or its title (its start). Every change is one commit on `queue` pushed at once: 3 tries, each failure a line in queue.log.
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { exactNames, noDots, titleOf } from './queuedir.ts'
import { slug as slugOf } from './records.ts'
import { withLock } from './records.mjs'
import { fromText, isRefused, LANES } from '../../devboard/hooks/reader/item.ts'
import { startItem } from '../../devboard/hooks/reader/lanes.ts'
import { builtOf, needOf, partFault } from '../../devboard/hooks/reader/needwait.ts'
import { RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { filesIn, oldIds, onceTo, pairsIn, relOf, sayTo, writePair } from './item.mjs'
import { PLAN_PREFIX, planOf } from './planworld.mjs'
import { folders } from './world.mjs'

const gitBin = () => process.env.QUEUE_GIT ?? '/usr/bin/git'     // a fixed path, not a search through PATH; the tests put a fake one

export const BRANCH = 'queue'
export { LANES }                                    // the queue's folders (lanetable.ts)
const TRIES = 3                                     // a push that lost: pulled and pushed again this many times

const f = folders()
export const ROOT = join(f.t, BRANCH)               // the worktree: dev/queue

const isDir = (path) => {
  try {
    return statSync(path).isDirectory()
  } catch {
    return false
  }
}

const gitTimeout = () => Number(process.env.QUEUE_GIT_TIMEOUT_MS) || 60000   // one hung git call must not hold the lock for ever

let held = false                                    // this process holds the lock already

// <fn>() with one change of the folder at a time on this Mac: the runner's sync and an agent's queue-add share the
// git index (a lock in state/; a change inside another keeps the one lock)
export function locked(fn) {
  if (held) return fn()
  return withLock(join(f.s, 'queue-folder.lock.d'), () => {
    held = true
    try {
      return fn()
    } finally {
      held = false
    }
  })
}

// git in <folder> (the queue worktree by default). Never in a folder that is no worktree of its own: git would go on
// in the clone around it and commit its files on main
export function git(args, folder = null) {
  if (folder === null && !existsSync(join(ROOT, '.git'))) return { status: 1, stdout: '', stderr: `${ROOT} is no git worktree` }
  const ran = spawnSync(gitBin(), ['-C', folder ?? ROOT, ...args],
    { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], timeout: gitTimeout() })
  if (ran.error?.code === 'ETIMEDOUT') say(`queue git timed out: ${args.join(' ')}`)   // the kill lets the lock go
  return { status: ran.status ?? 1, stdout: ran.stdout ?? '', stderr: ran.stderr ?? '' }
}

// One line in queue.log, as the runners write theirs
export const say = sayTo(f.log)

export const slug = (title) => slugOf(title) || 'item'

export { titleOf }

// The `queue` branch, new and empty: one commit on the empty tree, pushed. False when git said no
function makeBranch() {
  const tree = (spawnSync(gitBin(), ['-C', f.repo, 'hash-object', '-t', 'tree', '-w', '--stdin'], { input: '', encoding: 'utf8' })
    .stdout ?? '').trim()                            // the empty tree
  const made = spawnSync(gitBin(), ['-C', f.repo, 'commit-tree', tree, '-m', 'queue: the item files'], { encoding: 'utf8' })
  if (made.status) {
    say(`no new branch: ${(made.stderr ?? '').trim()}`)
    return false
  }
  return git(['branch', BRANCH, (made.stdout ?? '').trim()], f.repo).status === 0
}

// The worktree dev/queue on branch `queue`: there, or made from origin's branch, or from a new one pushed to origin.
// True when the folder works
export function ensure() {
  if (existsSync(join(ROOT, '.git'))) return true
  git(['fetch', '-q', 'origin', BRANCH], f.repo)
  const local = git(['rev-parse', '-q', '--verify', `refs/heads/${BRANCH}`], f.repo).status === 0
  const remote = git(['rev-parse', '-q', '--verify', `refs/remotes/origin/${BRANCH}`], f.repo).status === 0
  if (!local && remote) git(['branch', '--track', BRANCH, `origin/${BRANCH}`], f.repo)
  else if (!local && !makeBranch()) return false
  mkdirSync(dirname(ROOT), { recursive: true })
  const aside = ROOT + '.before'                    // files written by hand before the worktree was there: put back after
  if (isDir(ROOT)) renameSync(ROOT, aside)
  const added = git(['worktree', 'add', '-q', ROOT, BRANCH], f.repo)
  if (isDir(aside)) {
    if (added.status) {
      rmSync(ROOT, { recursive: true, force: true })
      renameSync(aside, ROOT)
    } else {
      cpSync(aside, ROOT, { recursive: true })
      rmSync(aside, { recursive: true, force: true })
    }
  }
  if (added.status) {
    say(`no worktree at ${ROOT}: ${added.stderr.trim()}`)
    return false
  }
  if (!remote) {
    const pushed = git(['push', '-q', '-u', 'origin', BRANCH])
    if (pushed.status) say(`the new branch was not pushed (offline?): ${pushed.stderr.trim()}`)
  }
  return true
}

export const folder = (lane) => join(ROOT, lane)

const tellOnce = onceTo(f.log)                      // the faults said already: one queue.log line each per process

// [{ name, text, file }] of the items of folder <where>, by name: the pairs (<id>.json + items/<id>.md) as their old
// text (item.mjs) and any old .item file; name has no extension, file is the real one
export const itemsIn = (where) => filesIn(ROOT, where, tellOnce)

export const items = (lane) => itemsIn(folder(lane))

const inState = (state, lane) => itemsIn(join(ROOT, state === 'queued' ? '' : state, lane))   // the items of a lane in a state

const titlesOf = (lane) => new Map(items(lane).map((i) => [noDots(titleOf(i.text)), i.name]))   // a title's id, for "Pinned: after"

// The name of the lane's item (queued, or in <state>: parked or later) whose file name is <start> (with .item or not), else
// whose whole title is it (its full stop or not), else (unless <exactOnly>) whose title starts so; null
export function find(lane, start, state = 'queued', exactOnly = false) {
  start = start.replace(/\.(item|json)$/, '')
  const found = inState(state, lane)
  const want = noDots(start)
  for (const same of [(n) => n === start, (n, t) => noDots(titleOf(t)) === want,
    ...(exactOnly ? [] : [(n, t) => noDots(titleOf(t)).startsWith(want)])]) {   // the file's name, the whole title, a start
    const hit = found.find((i) => same(i.name, i.text))
    if (hit) return hit.name
  }
  return null
}

// The names of the lane's items whose whole title is <title>
export const exact = (lane, title) => exactNames(items(lane), title)

// A new id for the item <name>: <name>, or <name>-2, -3 … while an .md of that name is taken, or an old .item file waits for
// the conversion under it (ids are unique in every lane and state)
function freshId(name) {
  const old = oldIds(ROOT)
  let id = name
  for (let n = 2; existsSync(join(ROOT, 'items', id + '.md')) || old.has(id); n++) id = `${name}-${n}`
  return id
}

// Why a part need (id#N) of <needs> cannot be: its item (any lane, any state) has fewer parts, or none; '' when each can. A
// need on an item not in the queue folders is kept as written, as a bare need is
function partFaultOf(needs) {
  const total = (id) => {
    for (const lane of LANES) {
      for (const dir of ['', 'later', 'parked', 'done']) {
        const own = pairsIn(ROOT, join(ROOT, dir, lane)).find((p) => p.item.id === id)
        if (own) return { found: true, total: own.item.content.length >= 2 ? own.item.content.length : builtOf(own.md).total }
      }
    }
    return { found: false }
  }
  for (const need of needs) {
    const { id, part } = needOf(need)
    const of = part === undefined ? { found: false } : total(id)
    const fault = of.found ? partFault(need, of.total) : ''
    if (fault) return fault
  }
  return ''
}

// <text> (the old "**title** *(S · kind)*" text) as a new pair in the lane's queue, or in later/ when it is Placed last;
// the id it got (<name>, or <name>-2, -3 … when taken), or Refused (nothing written)
export function add(lane, name, text) {
  const id = freshId(name)
  const got = fromText(id, lane, text, titlesOf(lane))
  if (isRefused(got)) return got
  const fault = partFaultOf(got.item.needs)
  if (fault) return { refused: `${id}: ${fault}` }
  const wrote = writePair(ROOT, got.later ? 'later' : 'queued', got.item, got.md)
  return isRefused(wrote) ? wrote : id
}

// Every plan file in state/plans/ of no queued item removed (the plans of items that shipped before they went with them);
// how many
export function dropOldPlans() {
  const dir = join(f.s, 'plans')
  if (!existsSync(ROOT) || !existsSync(dir)) return 0
  const keep = new Set(Object.keys(PLAN_PREFIX).flatMap((lane) => items(lane).map((i) => basename(planOf(f.s, lane, titleOf(i.text))))))
  const old = readdirSync(dir).filter((n) => n.endsWith('.md') && !keep.has(n))
  for (const n of old) rmSync(join(dir, n), { force: true })
  return old.length
}

// The shas the queue branch names for <lane>'s item titled <title> (its "done: <title> (<sha>)" commits); none when it never
// went to done/ (a title is the same with its final full stop or without)
export function shippedShas(lane, title) {
  const log = git(['log', '--format=%s', '--', lane, `done/${lane}`]).stdout.split('\n')
  return log.flatMap((s) => {
    const m = /^done: (.+) \(([0-9a-f]+)\)$/.exec(s)
    return m && noDots(m[1]) === noDots(title) ? [m[2]] : []
  })
}

// True when the lane's last "start: " line names the item titled <title> (its builder is on it now, or was when it ended with
// the item still queued); a lane has one builder, the Refactor lane two
export function isBuilding(lane, title) {
  let lines
  try {
    lines = readFileSync(f.log, 'utf8').split('\n')
  } catch {
    return false
  }
  const tags = RUNNERS.filter((r) => r.folder === lane).flatMap((r) => (r.id === 'refactor' ? [r.tag, '[refactor 2] '] : [r.tag]))
  return tags.some((tag) => {
    const start = lines.findLast((l) => l.slice(17).startsWith(`${tag}start: `))
    return start !== undefined && noDots(startItem(start)) === noDots(title)
  })
}

// The branch rebased on origin's and pushed: 3 tries. True when it went; false (said) when not
function pullPush() {
  for (let i = 0; i < TRIES; i++) {
    const pulled = git(['pull', '-q', '--rebase', 'origin', BRANCH])
    if (pulled.status && !pulled.stderr.includes("couldn't find remote ref")) {
      git(['rebase', '--abort'])
      say(`pull failed: ${pulled.stderr.trim()}`)
      continue
    }
    const pushed = git(['push', '-q', 'origin', `HEAD:${BRANCH}`])
    if (pushed.status === 0) return true
    say(`push failed: ${pushed.stderr.trim()}`)
  }
  return false
}

// Everything changed in the folder committed as one commit, then pulled and pushed. True when it is on origin
export const save = (message) => locked(() => {
  git(['add', '-A'])
  if (git(['diff', '--cached', '--quiet']).status) {
    const made = git(['commit', '-q', '-m', message])
    if (made.status) {
      say(`commit failed: ${made.stderr.trim() || made.stdout.trim()}`)
      return false
    }
  }
  return pullPush()
})

// The items/ files the JSON at <rel> names (its content), or [] when it cannot be read
function namedBy(rel) {
  try {
    const content = JSON.parse(readFileSync(join(ROOT, rel), 'utf8')).content
    return Array.isArray(content) ? content.filter((p) => typeof p === 'string') : []
  } catch {
    return []
  }
}

// How many part files the item <name> of <lane> has (a fold: 2 or more); 0 for no such item
export const partsOf = (lane, name) => (name ? namedBy(relOf('queued', lane, name)).length : 0)

export const titleIn = (lane, name, state = 'queued') => titleOf(inState(state, lane).find((i) => i.name === name)?.text ?? '') || name
