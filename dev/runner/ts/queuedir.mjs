// The queue as a folder of item files, read and written for real (the maintainer, 2026-10-21: "queue as a folder, ok"):
// an item is a pair, dev/queue/<lane>/<id>.json and dev/queue/items/<id>.md (item.mjs), a finished one in
// dev/queue/done/<lane>/, a valuable one for later in dev/queue/later/<lane>/ (the maintainer, 2026-10-27: "do we need an
// archive after all for valuable items that don't belong in park?"). A cut one with a Valuable line goes to later/, any
// other is deleted; one that shipped, is done, passed on main, merged or replaced leaves outright. Every move is one
// queue.log line (what, from, to, why, by whom): git on `queue` keeps the text. The folder is the worktree of a branch of its own, `queue` (no shared
// history with main, ignored by main: dev/.gitignore), so adding an item moves main never: no release re-cuts or stops.
// One file per item: a push that lost rebases and goes again, no clash. Which file goes first: queuedir.ts. By hand:
// run-queue.sh queuedir (tools/queuedir.mjs).
//
//   ensure                          the worktree there; made from origin's `queue`, else a new empty branch
//   sync                            old .item files turned into pairs (one commit), files written by hand committed
//                                   ("queue: added by hand: <names>"), the branch pulled and pushed; an orphan is said
//                                   in queue.log, nothing is committed by hand then
//   done <lane> <name> <sha>        the item to done/<lane>/ with its sha
//                                   then it leaves the disk (git keeps it); the items that waited for it are freed (shipped)
//   fold <lane> <size> <title> <id>...  queued items folded into one new item (their texts in order, the earliest queued time)
//   drop <lane> <name> <why>        the item to later/<lane>/ when it has a Valuable line, else deleted (git keeps it; the
//                                   log line names the commit to restore from); one that shipped, is done, passes on main,
//                                   merged or replaced leaves outright
//   remove <lane> <name> <word>     <word> starts the commit's line; parked: the item deleted (queued, later or parked);
//                                   any other word cuts it as drop does
//   later <lane> <name> <why>       the item (queued or parked) to later/<lane>/ with "Valuable: <why>"
//   move <lane> <name> <to lane>    the item to another lane, every field kept (queued time, needs, confirmed, pins)
//   queue-it <lane> <name>          a later item back in <lane>/, its queued time new
//   replace <lane> <name> <file> [sha]  the item's whole text replaced by <file>'s (a part built; with its commit); queued, later,
//                                   parked or done; a fold's first part goes to its own file
//   replace-part <lane> <name> <part> <file>  one listed part's text replaced by <file>'s
//   drop-part <lane> <name> <part> <why>      one part out of the fold's content and its file removed; not the last part
//                                   (all three are refused on an item its lane builds now, unless the runner or groom calls)
//   park <lane> <name> <why>        the item to parked/<lane>/ with its time and why (the board lists it)
//   retry <lane> <name> <why>       the item stays queued, pinned first and marked "Retry alone" (the tests runner builds it alone)
//   pin <lane> <name> <why>         the queued item first in its lane (pinned), the groom's move for a stuck lane's head; refused while it builds
//   unpark <lane> <name>            a parked item back into <lane>/ without them, its queued time new
//
// A move changes the JSON's folder and field; the .md stays. An old .item file is not moved: it is refused until `sync`
// has turned it into a pair. <name> is the item's id, or its title (its start). Every change is one commit on `queue`
// pushed at once: 3 tries, each failure a line in queue.log.
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, unlinkSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { inboxTitle } from '../../devboard/hooks/reader/asks.ts'
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { cutWhy, exactNames, isReplaced, noDots, titleOf } from './queuedir.ts'
import { laneOf } from './queuefile.ts'
import { slug as slugOf } from './records.ts'
import { withLock } from './records.mjs'
import { checkItem, fromText, isRefused, isVersion, LANES, textOf, toJson } from '../../devboard/hooks/reader/item.ts'
import { startItem } from '../../devboard/hooks/reader/lanes.ts'
import { builtOf, needOf, partFault } from '../../devboard/hooks/reader/needwait.ts'
import { RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { marks, VIP_LANES, vipDone } from './vip.ts'
import { convertAll, deletePair, FOLDERS, filesIn, filesOf, moveItem, notQueuedTo, oldIds, onceTo, pairsIn, readAll, readItem, relOf, sayTo,
  writeAtomic, writeItem, writePair } from './item.mjs'
import { PLAN_PREFIX, planOf } from './planworld.mjs'
import { folders, readText } from './world.mjs'

const gitBin = () => process.env.QUEUE_GIT ?? '/usr/bin/git'     // a fixed path, not a search through PATH; the tests put a fake one

export const BRANCH = 'queue'
export { LANES }                                    // the queue's folders (lanetable.ts)
const INBOXES = RUNNERS.filter((r) => r.id !== 'tools').map((r) => ({ dir: r.id === 'app' ? '' : r.folder, lane: r.folder }))   // under inbox/; the tools runner has none
const TRIES = 3                                     // a push that lost: pulled and pushed again this many times
const DONE_WORD = { tools: 'Done' }                 // the line a finished item gets; the other lanes: "Shipped"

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
export const notQueued = notQueuedTo(f.log)        // the same for the "not queued:" line the board's Errors shows

// One queue.log line for a move: what, from, to, why, by whom (QUEUE_BY: the runner or the groom say so; else by hand)
const moved = (lane, title, from, to, why) => say(`${lane}: ${title}: ${from} → ${to} (${why}) by ${process.env.QUEUE_BY || 'hand'}`)

// [{ name, text, file }] of the items of folder <where>, by name: the pairs (<id>.json + items/<id>.md) as their old
// text (item.mjs) and any old .item file; name has no extension, file is the real one
export const itemsIn = (where) => filesIn(ROOT, where, tellOnce)

export const items = (lane) => itemsIn(folder(lane))

const inState = (state, lane) => itemsIn(join(ROOT, state === 'queued' ? '' : state, lane))   // the items of a lane in a state

// The path under ROOT of the pair <name> of <lane> in <state>, when its JSON is there; else Refused: an old .item file
// waits for the conversion (sync)
function pairAt(state, lane, name) {
  const rel = relOf(state, lane, name)
  return existsSync(join(ROOT, rel)) ? rel : { refused: `${rel.replace(/\.json$/, '')}: not a pair yet (waits for the conversion)` }
}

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

// The first of <states> that has the item's JSON (else the first: pairAt says why not)
const whereIs = (lane, name, states) => states.find((s) => existsSync(join(ROOT, relOf(s, lane, name)))) ?? states[0]

// The pair deleted (queued, or in later/), no questions: one just written and taken back. The function that puts it back, or
// Refused
export function discard(lane, name) {
  const pair = pairAt(whereIs(lane, name, ['queued', 'later']), lane, name)
  return isRefused(pair) ? pair : deletePair(ROOT, pair)
}

// The pair at <rel> (in <from>) deleted when git has all its files as they are: the log line names the commit to restore them
// from. Else Refused: kept (a file git never saw, or changed since, would not come back whole). The function that writes
// them back, or Refused
function deleteSaved(lane, rel, from, why) {
  const item = readItem(ROOT, rel)
  if (isRefused(item)) return item
  const files = filesOf(rel, item)
  if (files.some((p) => git(['cat-file', '-e', `HEAD:${p}`]).status)) return { refused: `${rel}: not in git yet, kept` }
  if (git(['status', '--porcelain', '--', ...files]).stdout.trim()) return { refused: `${rel}: changed since the last commit, kept` }
  const sha = git(['rev-parse', '--short', 'HEAD']).stdout.trim()
  const undo = deletePair(ROOT, rel)
  moved(lane, item.title, from, 'gone', `${why}; restore from ${sha}`)
  return undo
}

// The pair deleted, from the queue, later/ or parked/ (the first it is in), the log line saying <why>; Refused when it cannot
// (see deleteSaved)
export function remove(lane, name, why = 'removed') {
  const from = whereIs(lane, name, ['queued', 'later', 'parked'])
  const pair = pairAt(from, lane, name)
  return isRefused(pair) ? pair : deleteSaved(lane, pair, from, why)
}

// The item <name> of <lane> moved from state <from> to <to>, <change>(its fields) written, one queue.log line with <why>; the
// new path or Refused
function move(lane, name, from, to, change, why) {
  const pair = pairAt(from, lane, name)
  if (isRefused(pair)) return pair
  let title = name
  const went = moveItem(ROOT, pair, to, (i) => {
    title = i.title
    return change(i)
  })
  if (!isRefused(went)) moved(lane, title, from, to, why)
  if (!isRefused(went) && (to === 'done' || to === 'parked')) rmSync(planOf(f.s, lane, title), { force: true })   // its plan has done its work
  return went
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

// The item moved to done/<lane>/ with <mark>: its JSON with done {sha} or {version}; Refused when that is no sha
export function done(lane, name, mark) {
  const key = Object.keys(VIP_LANES).find((k) => VIP_LANES[k].folder === lane)   // the lane's VIP marks (state/vip-<lane>.json)
  const files = { read: (n) => readText(join(f.s, n)), write: (n, t) => writeFileSync(join(f.s, n), t), remove: (n) => rmSync(join(f.s, n), { force: true }) }
  const vip = key !== undefined && marks(files, key).some((m) => m.item === name)   // built first as a VIP: Done keeps its tag
  const went = move(lane, name, 'queued', 'done', (i) => ({ ...i, done: isVersion(mark) ? { version: mark } : { sha: mark }, ...(vip ? { vip: true } : {}) }), `done ${mark}`)
  if (vip && !isRefused(went)) vipDone(files, key, name)   // it ships: its mark goes with it
  return went
}

const STATES = [['queued', ''], ['later', 'later'], ['parked', 'parked']]   // where an item waits: its state and its folder
const waiting = () => LANES.flatMap((lane) => STATES.flatMap(([state, dir]) =>
  pairsIn(ROOT, join(ROOT, dir, lane)).map(({ item }) => ({ state, item }))))   // every item that is queued, later or parked

// The needs on the items <ids> changed to <to> (a part need id#N too), or dropped when <to> is null; a need said twice stays
// once. A later or parked item that has no need left goes to the queue (<why> in the log). The titles of those that went
export function retarget(ids, to, why) {
  const back = []
  for (const { state, item } of waiting()) {
    if (!item.needs.some((n) => ids.includes(needOf(n).id))) continue
    const needs = [...new Set(item.needs.flatMap((n) => (ids.includes(needOf(n).id) ? (to ? [to] : []) : [n])))]
    if (isRefused(writeItem(ROOT, state, { ...item, needs })) || needs.length || state === 'queued') continue
    const went = state === 'parked' ? unpark(item.lane, item.id, why)
      : move(item.lane, item.id, 'later', 'queued', (i) => ({ ...i, queued: ymdhm(new Date()) }), why)
    if (!isRefused(went)) back.push(item.title)
  }
  return back
}

// The done item <name> of <lane> leaves the disk (git keeps it in the done commit), except a text file another item lists;
// the items that waited for it are freed. The titles of those that went back into the queue
export function shipped(lane, name, title) {
  const rel = relOf('done', lane, name)
  const item = readItem(ROOT, rel)
  if (isRefused(item)) return []
  const listed = new Set(waiting().flatMap((w) => filesOf('', w.item)))
  filesOf(rel, item).filter((p) => !listed.has(p)).forEach((p) => rmSync(join(ROOT, p), { force: true }))
  return retarget([name], null, `waits for ${title} done`)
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

// The item's whole text replaced by <text>: its fields and .md made from the text again; throws the fault's line when the
// text makes no item. What a text cannot hold stays: the group, the steps and the .md after the first. Words that open
// without a bold title (a build wrote only the .md's words, 2026-10-30) keep the item's own head: title, tag, Queued ...
// <state>: where the item stands (queued, later or parked); a later or parked one keeps the queued, valuable, parked and cut
// fields the new text does not give (the groom rewrites a path, not a reason); a done one keeps its done mark. The first text
// goes to the item's own first file, whatever its name (a fold's parts after it stay as they are)
export function replace(lane, name, text, state = 'queued') {
  const pair = pairAt(state, lane, name)
  const old = isRefused(pair) ? pair : readItem(ROOT, pair)
  const headed = isRefused(old) || /^\s*(?:- |\d+\. )?\*\*/.test(text) ? text : textOf(old, '') + text
  const got = isRefused(old) ? old : fromText(name, lane, headed, titlesOf(lane))
  const fault = isRefused(got) ? '' : partFaultOf(got.item.needs)
  if (fault) throw new Error(`${name}: ${fault}`)
  const kept = isRefused(got) ? {} : Object.fromEntries(     // a queued item keeps its queued time too when the new text has none
    ['queued', 'valuable', 'parked', 'cut', 'done'].filter((k) => got.item[k] === undefined && old[k] !== undefined).map((k) => [k, old[k]]))
  const wrote = isRefused(got) ? got : writePair(ROOT, state,
    { ...got.item, ...kept, group: old.group, steps: old.steps, content: old.content }, got.md)
  if (isRefused(wrote)) throw new Error(wrote.refused)
}

// The item <name> of <lane> (in <state>) moved to the lane <to>, every field kept: queued time, needs, confirmed, pins. Its .md
// stays where it is (items/ holds no lane). The new path or Refused
export function moveLane(lane, name, to, state = 'queued') {
  const pair = pairAt(state, lane, name)
  if (isRefused(pair)) return pair
  if (!LANES.includes(to) || to === lane) return { refused: `${pair}: no other lane '${to}'` }
  const at = relOf(state, to, name)
  if (existsSync(join(ROOT, at))) return { refused: `${at}: already there` }
  const title = titleIn(lane, name, state)
  const went = moveItem(ROOT, pair, state, (i) => ({ ...i, lane: to }))
  if (!isRefused(went)) say(`${lane}: ${title}: moved to the ${to} lane by ${process.env.QUEUE_BY || 'hand'}`)
  return went
}

// The item's part file named <part> (its path under items/, or that file's name), else throws
function partOf(old, part) {
  const hit = old.content.find((p) => p === part || basename(p) === part)
  if (!hit) throw new Error(`${old.id}: no part '${part}' (its parts: ${old.content.map((p) => basename(p)).join(', ')})`)
  return hit
}

// The text of the part <part> of the item (queued, later, parked or done) replaced by <text>, the others untouched; throws
// when the item has no such part
export function replacePart(lane, name, part, text, state = 'queued') {
  const pair = pairAt(state, lane, name)
  if (isRefused(pair)) throw new Error(pair.refused)
  const old = readItem(ROOT, pair)
  if (isRefused(old)) throw new Error(old.refused)
  writeAtomic(join(ROOT, partOf(old, part)), text)
}

// The part <part> taken out of the item's content and its file removed; throws when it is no part or the item's last
export function dropPart(lane, name, part, state = 'queued') {
  const pair = pairAt(state, lane, name)
  if (isRefused(pair)) throw new Error(pair.refused)
  const old = readItem(ROOT, pair)
  if (isRefused(old)) throw new Error(old.refused)
  const gone = partOf(old, part)
  if (old.content.length < 2) throw new Error(`${old.id}: '${part}' is its last part; remove the item instead`)
  const wrote = writeItem(ROOT, state, { ...old, content: old.content.filter((p) => p !== gone) })
  if (isRefused(wrote)) throw new Error(wrote.refused)
  rmSync(join(ROOT, gone), { force: true })         // after the JSON: a crash between leaves a stray file, which sync removes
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

// <text> written as a parked pair of the lane with <why> (a cut when it starts "cut: ") at <at>; its id (<name>, or <name>-2,
// -3 … when taken), or Refused
function writeParked(lane, name, text, why, at) {
  const id = freshId(name)
  const got = fromText(id, lane, text, titlesOf(lane))
  if (isRefused(got)) return got
  const now = ymdhm(at)
  const mark = why.startsWith('cut: ') ? { cut: { at: now, why: why.slice(5) } } : { parked: { at: now, why } }
  const wrote = writePair(ROOT, 'parked', { ...got.item, parked: undefined, cut: undefined, ...mark }, got.md)
  return isRefused(wrote) ? wrote : id
}

// A cut item's <text> kept parked with <why>. The same title and text parked before is not written again (a removal applied
// twice). Its id there, or Refused
export function keepParked(lane, name, text, why, at = new Date()) {
  const got = fromText(name, lane, text, titlesOf(lane))
  const had = isRefused(got) ? undefined : pairsIn(ROOT, join(ROOT, 'parked', lane)).find((p) =>
    noDots(p.item.title) === noDots(got.item.title) && p.md.trim() === got.md.trim())
  return had ? had.item.id : writeParked(lane, name, text.trimEnd(), why, at)
}

// <text> of a cut item parked with "cut: <why>"; one that shipped, is done, passes on main, merged or was replaced
// (isReplaced) leaves outright, one queue.log line. Its id in Parked; null when it left
export function cut(lane, name, text, why) {
  if (!isReplaced(why)) return keepParked(lane, name, text, cutWhy(why))
  leftSaid(lane, titleOf(text), why)
  return null
}

const leftSaid = (lane, title, why) => moved(lane, title, 'queued', 'gone', why)

// An item of a WORK.md list ("3. **title** ...", its next lines indented: queuefile.ts find) cut as a file's text, the
// number or dash and the list's indent (any width) out; its lane by its tag (bugs, else app) unless named. Its name in
// Parked; null for no item, or one that left (cut)
export function cutListed(block, why, lane = null) {
  if (!block.trim()) return null
  const [first, ...rest] = block.split('\n')
  const indent = Math.min(...rest.filter((l) => l.trim()).map((l) => l.length - l.trimStart().length), 99)
  const text = [first.replace(/^(?:\d+\.|-) /, ''), ...rest.map((l) => (l.trim() ? l.slice(indent) : ''))].join('\n')
  return cut(lane ?? (laneOf(text) === 'bugs' ? 'bugs' : 'app'), slug(titleOf(text)), text, why)
}

// The lane's item kept in parked/<lane>/ with <why>, its JSON moved there
export function park(lane, name, why, at = new Date()) {
  return move(lane, name, 'queued', 'parked', (i) => ({ ...i, parked: { at: ymdhm(at), why } }), why)
}

// The inbox file (dev/inbox/, inbox/bugs/, inbox/tests/) whose title is <title> kept in parked/<lane>/ with <why>, the
// file out of the inbox (the board's Park on a row the runner has not yet put in a queue). The title; null when no file;
// Refused when the file makes no item (it stays)
export function parkInbox(title, why, at = new Date()) {
  const want = noDots(title)
  for (const { dir, lane } of INBOXES) {
    const where = join(f.t, 'inbox', dir)
    const file = itemsIn(where).find((i) => noDots(inboxTitle(i.text)) === want || noDots(titleOf(i.text)) === want)
    if (!file) continue
    const text = file.text.replace(/\s+$/, '')
    const wrote = writeParked(lane, slug(titleOf(text) || title), text, why, at)
    if (isRefused(wrote)) return wrote
    unlinkSync(join(where, file.name + '.item'))
    return titleOf(text) || title
  }
  return null
}

// The item kept queued, pinned to the top and marked "Retry alone: <why>": the tests runner builds it alone next
export function retry(lane, name, why) {
  return move(lane, name, 'queued', 'queued', (i) => ({ ...i, pinned: true, retry: why }), `retry alone: ${why}`)
}

// The item kept queued and pinned to the top of its lane (the groom pins the head of a lane that cannot build)
export function pin(lane, name, why) {
  return move(lane, name, 'queued', 'queued', (i) => ({ ...i, pinned: true }), `pinned first: ${why}`)
}

const unmarked = ({ parked, cut: gone, retry: _r, ...i }) => i   // the item without its parked, cut and retry fields

// The parked item back in <lane>/ without its parked and cut fields, its queued time new (the age starts again: the maintainer,
// 2026-10-27: "yes to both, reset age on return"); its id, or Refused.
export function unpark(lane, name, why = 'unparked') {
  const back = move(lane, name, 'parked', 'queued', (i) => ({ ...unmarked(i), queued: ymdhm(new Date()) }), why)
  return isRefused(back) ? back : name
}

// The item (queued or parked) kept in later/<lane>/ with "Valuable: <why>", its parked and cut fields off; the new path or
// Refused
export function later(lane, name, why) {
  return move(lane, name, whereIs(lane, name, ['queued', 'parked']), 'later', (i) => ({ ...unmarked(i), valuable: why }), why)
}

// The later item back in <lane>/ with a new queued time (its Valuable line stays: a cut sends it back to later/); the new path
// or Refused
export function queueIt(lane, name) {
  return move(lane, name, 'later', 'queued', (i) => ({ ...i, queued: ymdhm(new Date()) }), 'queued again')
}

// The lane's item cut with <why>: one with a Valuable line goes to later/, any other is deleted (git keeps it: deleteSaved),
// one that shipped, is done, passes on main, merged or was replaced leaves outright. { to: 'later' | 'deleted' | 'left' }, or
// Refused (kept)
export function drop(lane, name, why) {
  const pair = pairAt('queued', lane, name)
  if (isRefused(pair)) return pair
  const item = readItem(ROOT, pair)
  if (isRefused(item)) return item
  if (isReplaced(why)) {
    leftSaid(lane, item.title, why)
    deletePair(ROOT, pair)
    return { to: 'left' }
  }
  const went = item.valuable === undefined ? deleteSaved(lane, pair, 'queued', why) : move(lane, name, 'queued', 'later', (i) => i, why)
  return isRefused(went) ? went : { to: item.valuable === undefined ? 'deleted' : 'later' }
}

// A parked pair deleted: the item went back through another door
export function forget(lane, name) {
  const pair = pairAt('parked', lane, name)
  return isRefused(pair) ? pair : deletePair(ROOT, pair)
}

// The cuts' (and unparks') changes committed and pushed, when the worktree is there (else the next sync takes them)
export const saveCuts = (message) => existsSync(join(ROOT, '.git')) && save(message)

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

// The paths of the item files (.item, .json, .md) changed or new in the folder (not yet committed), under the folder
const byHand = () => git(['status', '--porcelain', '-uall']).stdout.split('\n').filter((l) => /\.(item|json|md)$/.test(l))
  .map((l) => l.slice(3))

// A hand-written JSON whose only wrong field is its lane, in a lane folder (<lane>/, parked|later|done/<lane>/): the lane
// taken from the folder (2026-11-04: two error items were written with the wrong lane and held the whole queue)
function laneFromFolder() {
  for (const folder of FOLDERS) {
    for (const lane of LANES) {
      const dir = join(ROOT, folder + lane)
      if (!existsSync(dir)) continue
      for (const name of readdirSync(dir).filter((n) => n.endsWith('.json'))) {
        const rel = `${folder}${lane}/${name}`
        const got = readItem(ROOT, rel)
        if (!isRefused(got) || !got.refused.includes(' but its folder is ')) continue
        let json
        try {
          json = JSON.parse(readFileSync(join(ROOT, rel), 'utf8'))
        } catch {
          continue
        }
        const fixed = checkItem({ ...json, lane }, rel)
        if (!isRefused(fixed)) writeFileSync(join(ROOT, rel), toJson(fixed))
      }
    }
  }
}

// A folder under the queue that is no lane (a rename half done): the sweep below removes nothing then
const MAX_STRAYS = 5                                // more files than this at once is a fault, not a stray (2026-11-08: 174 lost)
const dirsIn = (dir) => existsSync(dir) ? readdirSync(dir, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name) : []
const hasUnknownFolder = () => {
  const top = dirsIn(ROOT).filter((n) => !n.startsWith('.') && n !== 'items' && !FOLDERS.includes(n + '/'))
  const states = FOLDERS.filter(Boolean).flatMap((f) => dirsIn(join(ROOT, f)))   // parked/, later/, done/ hold lanes only
  return [...top, ...states].some((n) => !LANES.includes(n))
}

// A committed items/ file no item names (left by a hand edit that dropped its item) git removes; one not yet committed stays
const dropStrays = () => {
  if (hasUnknownFolder()) return 0
  const found = readAll(ROOT)
  const owned = found.refused.flatMap((l) => namedBy(/^(\S+?): /.exec(l)?.[1] ?? ''))   // a refused JSON still owns its .md
  const strays = found.orphans.map((l) => /^(items\/.*\.md): no item names it$/.exec(l)?.[1]).filter(Boolean)
    .filter((md) => !owned.includes(md))
    .filter((md) => git(['ls-files', '--error-unmatch', md]).status === 0)
  if (!strays.length || strays.length > MAX_STRAYS) return 0
  strays.forEach((md) => git(['rm', '-q', '-f', md]))
  return strays.length
}

// The old .item files turned into pairs in one commit; else what does not fit (a refused file, an orphan, a conversion that
// failed) said in queue.log, once each, with one "not queued:" line each for the board's Errors; a conversion that failed
// commits nothing by hand, any other fault leaves out only its own files (a refused JSON, its .md, an orphan .md), and
// the good files written by hand are committed (2026-11-04: one bad file held the whole queue). Then the branch pulled and pushed
export const sync = () => locked(() => {
  const gone = existsSync(join(ROOT, '.git')) ? dropStrays() : 0
  if (gone) return save(`queue: ${gone} items/ file(s) no item names removed`)
  const old = convertAll(ROOT)
  if (old.count) {
    old.notes.forEach(tellOnce)
    return save(`queue: every item as <id>.json + items/<id>.md (${old.count})`)
  }
  if (old.faults) {
    old.faults.forEach(tellOnce)
    notQueued(`queue conversion: ${old.faults[0]}; the .item files stay`)
    return pullPush()
  }
  if (existsSync(join(ROOT, '.git'))) laneFromFolder()
  const found = readAll(ROOT)
  const fileOf = (fault) => /^(\S+?): /.exec(fault)?.[1] ?? ''
  const mds = found.refused.flatMap((fault) => namedBy(fileOf(fault)))   // a refused JSON's .md is no orphan to say again
  const faults = [...found.refused, ...found.orphans.filter((fault) => !mds.includes(fileOf(fault)))]
  faults.forEach((fault) => {
    tellOnce(fault)
    notQueued(`queue check: ${fault}; left out of the commit`)
  })
  const left = new Set([...faults.map(fileOf), ...mds])
  const names = byHand().filter((p) => !left.has(p))
  if (!names.length) return pullPush()
  git(['add', '--', ...names])
  const made = git(['commit', '-q', '-m', `queue: added by hand: ${names.map((p) => basename(p)).join(', ')}`])
  if (made.status) {
    say(`commit failed: ${made.stderr.trim() || made.stdout.trim()}`)
    return false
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

// The queued items <ids> of <lane> folded into one new item titled <title>, of size <size>: their text files in order, the
// kind of the first, the earliest queued time, pinned when any is, their Confirmed and Waits lines joined, their needs joined
// (but not those on one another). Each part's JSON goes, its .md stays; every need on a part now names the fold. The new id,
// or Refused (nothing written) when a part is missing or building
export function fold(lane, size, title, ids) {
  if (new Set(ids).size !== ids.length) return { refused: `fold: an item named twice in ` }
  const parts = ids.map((id) => readItem(ROOT, relOf('queued', lane, id)))
  const bad = parts.find(isRefused)
  if (bad) return bad
  const building = parts.find((p) => isBuilding(lane, p.title))
  if (building) return { refused: `${building.id}: building now, fold it after the build ends` }
  const base = slug(title)
  let id = freshId(base)
  for (let n = 2; LANES.some((l) => FOLDERS.some((d) => existsSync(join(ROOT, d, l, id + '.json')))); n++) id = `${base}-${n}`   // a fold has no .md of its own: its id is free only when no JSON has it
  const times = parts.flatMap((p) => (p.queued === undefined ? [] : [p.queued])).sort()
  const joined = (key) => parts.flatMap((p) => p[key])
  const made = { id, title, size, kind: parts[0].kind, lane, content: joined('content'), queued: times[0],
    ...(parts.some((p) => p.pinned) ? { pinned: true } : {}), confirmed: joined('confirmed'), waits: joined('waits'),
    needs: [...new Set(joined('needs'))].filter((n) => !ids.includes(needOf(n).id)), steps: joined('steps') }
  const wrote = writeItem(ROOT, 'queued', made)
  if (isRefused(wrote)) return wrote
  ids.forEach((p) => unlinkSync(join(ROOT, relOf('queued', lane, p))))   // after the new JSON: nothing is lost on a crash
  retarget(ids, id, `folded into ${title}`)
  say(`${lane}: folded ${ids.length} items into ${title} by ${process.env.QUEUE_BY || 'hand'}`)
  return id
}

// How many part files the item <name> of <lane> has (a fold: 2 or more); 0 for no such item
export const partsOf = (lane, name) => (name ? namedBy(relOf('queued', lane, name)).length : 0)

export const titleIn = (lane, name, state = 'queued') => titleOf(inState(state, lane).find((i) => i.name === name)?.text ?? '') || name

export const USAGE = `queuedir: the queue as a folder of item files (dev/queue/<lane>/<id>.json and dev/queue/items/<id>.md)
  run-queue.sh queuedir ensure                        the worktree there
  run-queue.sh queuedir sync                          old .item files made pairs, files written by hand committed, branch pulled and pushed
  run-queue.sh queuedir done <lane> <name> <sha>      the item to done/<lane>/ with its sha
                                                      then it leaves the disk (git keeps it) and frees the items that waited for it
  run-queue.sh queuedir fold <lane> <size> <title> <id> <id>...  queued items folded into one: their texts in order, the earliest time,
                                                      the needs on a part now on the fold (refused on one being built)
  run-queue.sh queuedir drop <lane> <name> <why>      the item to later/<lane>/ when it has a Valuable line, else deleted
                                                      (git keeps it); one that shipped, is done, passes on main, merged or
                                                      was replaced leaves outright
  run-queue.sh queuedir remove <lane> <name> <word>   parked: the item deleted (queued, later or parked); another
                                                      word cuts a queued one as drop does; <word> starts the commit's line
  run-queue.sh queuedir replace <lane> <name> <file> [sha]  the item's whole text replaced by <file>'s (a part built; queued, later, parked or done)
  run-queue.sh queuedir replace-part <lane> <name> <part> <file>  one part's text replaced by <file>'s (queued, later, parked or done)
  run-queue.sh queuedir drop-part <lane> <name> <part> <why>  one part out of a fold, its file removed; the last part is refused
                                                      (replace, replace-part and drop-part are refused on an item being built)
  run-queue.sh queuedir park <lane> <name> <why>      the item to parked/<lane>/ with its time and why
  run-queue.sh queuedir parkinbox <title> <why>       an inbox file (dev/inbox/, bugs/, tests/) to a parked item with its time and why
  run-queue.sh queuedir retry <lane> <name> <why>      the item stays queued, pinned first, marked 'Retry alone: <why>'
  run-queue.sh queuedir pin <lane> <name> <why>        the queued item first in its lane, pinned (refused while it builds)
  run-queue.sh queuedir unpark <lane> <name>          a parked item back in the lane, parked and cut off, its queued time new
  run-queue.sh queuedir later <lane> <name> <why>     the item (queued or parked) to later/<lane>/ with 'Valuable: <why>'
  run-queue.sh queuedir move <lane> <name> <to lane>  the item to another lane, queued time, needs, confirmed and pins kept
  run-queue.sh queuedir queue-it <lane> <name>        a later item back in the lane, its queued time new
<lane>: ${LANES.join(', ')}`

// Where a verb looks for its item, in this order; the others: queued
const WHERE = { unpark: ['parked'], move: ['queued', 'later', 'parked'], later: ['queued', 'parked'], 'queue-it': ['later'], remove: ['queued', 'later', 'parked'],
  replace: ['queued', 'later', 'parked', 'done'], 'replace-part': ['queued', 'later', 'parked', 'done'], 'drop-part': ['queued', 'later', 'parked'] }
const SHORT = ['unpark', 'queue-it']                // verbs with no word after the name
const TEXT = ['replace', 'replace-part', 'drop-part']   // the verbs that rewrite an item's text: refused on one that is building

// One call, as run-queue.sh queuedir has it: true when it went; a wrong call or no such item says so and exits 1 (once
// the lock is let go: a mkdir lock left behind would hold the next change 2 min)
export function run(args) {
  if (args[0] === 'ensure' && args.length === 1) return ensure()
  if (!ensure()) return false
  if (args[0] === 'sync' && args.length === 1) return sync()
  const wrong = (said) => {
    console.error(said)
    process.exit(1)
  }
  if (args[0] === 'parkinbox' && args.length === 3) {
    const went = locked(() => {
      const title = parkInbox(args[1], args[2])
      if (isRefused(title)) return title.refused
      return title === null ? `queuedir parkinbox: no inbox item '${args[1]}'` : save(`parked: ${title}`)
    })
    return typeof went === 'string' ? wrong(went) : went
  }
  if (args[0] === 'fold' && args.length >= 6 && LANES.includes(args[1])) {   // fold <lane> <size> <title> <id> <id>...
    const [, lane, size, title, ...asked] = args
    const went = locked(() => {
      const ids = asked.map((a) => find(lane, a, 'queued', true))
      if (ids.includes(null)) return `queuedir fold: no ${lane} item '${asked[ids.indexOf(null)]}'`
      const made = fold(lane, size, title, ids)
      if (isRefused(made)) return made.refused
      return save(`fold: ${title} (${ids.length} parts)`)
    })
    return typeof went === 'string' ? wrong(went) : went
  }
  const wanted = SHORT.includes(args[0]) ? 3 : ['replace-part', 'drop-part'].includes(args[0]) || (args[0] === 'replace' && args.length === 5) ? 5 : 4   // replace may name its commit
  if (args.length !== wanted || !LANES.includes(args[1]) ||
    !['done', 'drop', 'remove', 'park', 'retry', 'pin', 'later', 'move', ...TEXT, ...SHORT].includes(args[0])) wrong(USAGE)
  const [how, lane, start, last, sha] = args       // replace-part: last is the part, sha its text file; drop-part: sha is why
  const went = locked(() => {
    const states = WHERE[how] ?? ['queued']
    const seek = (exactOnly) => states.map((s) => [s, find(lane, start, s, exactOnly)]).find(([, n]) => n)
    const looked = seek(true) ?? seek(false)         // a whole name or title in any folder beats a start of one
    if (!looked) return `queuedir ${how}: no ${lane} item '${start}'`
    const [state, name] = looked
    const title = titleIn(lane, name, state)
    const saved = (moved, message) => {             // a refused move: said for the board's Errors too, nothing committed
      if (!isRefused(moved)) return save(message)
      notQueued(`queue move: ${moved.refused}`)
      return moved.refused
    }
    if (how === 'unpark') return saved(unpark(lane, name), `unparked: ${title}`)
    if (how === 'done') {                           // two commits: the done file first, then gone from the disk, the waiting freed
      const to = done(lane, name, last)
      const first = saved(to, `done: ${title} (${last})`)
      if (isRefused(to) || first !== true) return first   // a done commit that did not go: the files stay
      const back = shipped(lane, name, title)
      return save(`shipped: ${title}${back.length ? ` · ${back.length} back in the queue` : ''}`)
    }
    if (how === 'park') return saved(park(lane, name, last), `parked: ${title}`)
    if (how === 'retry') return saved(retry(lane, name, last), `retry alone: ${title}`)
    if (how === 'pin') return isBuilding(lane, title) ? `queuedir pin: '${title}' is building now` : saved(pin(lane, name, last), `pinned: ${title}`)
    if (how === 'later') return saved(later(lane, name, last), `later: ${title}`)
    if (how === 'move') return saved(moveLane(lane, name, last, state), `moved: ${title} (${lane} to ${last})`)
    if (how === 'queue-it') return saved(queueIt(lane, name), `queued again: ${title}`)
    if (how === 'drop') return saved(drop(lane, name, last), `cut: ${title}`)
    if (how === 'remove') return saved(last === 'parked' || state !== 'queued' ? remove(lane, name) : drop(lane, name, last), `${last}: ${title}`)
    if (state === 'queued' && !process.env.QUEUE_BY && isBuilding(lane, title)) {   // the runner's own replace (it marks a part built) goes
      return `queuedir ${how}: '${title}' is building now (the last start: line of the ${lane} lane names it); change it after the build ends`
    }
    try {
      if (how === 'replace-part') replacePart(lane, name, last, readFileSync(sha, 'utf8'), state)
      else if (how === 'drop-part') dropPart(lane, name, last, state)
      else replace(lane, name, readFileSync(last, 'utf8'), state)
    } catch (e) {
      return e.message                              // the new text makes no item, or no such part: said, nothing committed
    }
    if (how === 'replace-part') return save(`words: ${title} (${basename(last)})`)
    if (how === 'drop-part') {
      say(`${lane}: ${title}: part ${basename(last)} dropped (${sha}) by ${process.env.QUEUE_BY || 'hand'}`)
      return save(`part dropped: ${title} (${basename(last)}: ${sha})`)
    }
    return save(`part: ${title}${sha ? ` (${sha})` : ''}`)   // the commit lists it in Tools Done (board-window/src/reader/done.rs)
  })
  return typeof went === 'string' ? wrong(went) : went
}
