// The queue's item files, read and written for real (devboard/hooks/reader/item.ts says what an item is): the JSON of an
// item in its state's folder under dev/queue (<lane>/<id>.json, parked|later|done/<lane>/<id>.json), its prose in
// items/<id>.md. The runners read the pairs, and the old .item files of the inboxes (filesIn); every new item is a pair.
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, unlinkSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, relative } from 'node:path'
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { checkItem, isRefused, LANES, textOf, toJson } from '../../devboard/hooks/reader/item.ts'

const STATE_OF = { '': 'queued', 'parked/': 'parked', 'later/': 'later', 'done/': 'done' }   // the folder before the lane: queued has none
export const FOLDERS = Object.keys(STATE_OF)

// The item at <rel> (its path under <root>, the queue folder) or { refused } with one line
export function readItem(root, rel) {
  let json
  try {
    json = JSON.parse(readFileSync(join(root, rel), 'utf8'))
  } catch (e) {
    return { refused: `${rel}: ${String(e.message).split('\n')[0]}` }
  }
  return checkItem(json, rel)
}

// The prose of <item> (its first .md); '' when the file is missing (the orphan check says it)
function mdOf(root, item) {
  try {
    return readFileSync(join(root, item.content[0]), 'utf8')
  } catch {
    return ''
  }
}

// [{ item, md, file }] of the pairs (<id>.json) in folder <where> under <root> (the queue folder), by file name; a faulty
// one is skipped and <refuse>(its line) is called
export function pairsIn(root, where, refuse = () => {}) {
  const rel = relative(root, where)
  let names = []
  try {
    names = rel.startsWith('..') ? [] : readdirSync(where).filter((n) => n.endsWith('.json') && !n.startsWith('.')).sort()
  } catch {}
  const found = []
  for (const file of names) {
    const item = readItem(root, rel ? `${rel}/${file}` : file)
    if (isRefused(item)) refuse(item.refused)
    else found.push({ item, md: mdOf(root, item), file })
  }
  return found
}

// [{ name, text, file }] of the items in folder <where> by file name: its pairs, each rebuilt as its old .item text (textOf), and its old .item
// files (the inboxes'). <name> has no extension, <file> is the real name. A faulty pair is skipped and <refuse>(its line) is called.
export function filesIn(root, where, refuse = () => {}) {
  const pairs = pairsIn(root, where, refuse)
  const found = pairs.map(({ item, md, file }) => ({ name: item.id, text: textOf(item, md), file }))
  let olds = []
  try {
    olds = readdirSync(where).filter((n) => n.endsWith('.item') && !n.startsWith('.')).sort()
  } catch {}
  for (const file of olds) {
    try {
      found.push({ name: file.slice(0, -5), text: readFileSync(join(where, file), 'utf8'), file })
    } catch {}                                      // moved away since the listing: not there
  }
  return found.sort((a, b) => (a.file < b.file ? -1 : 1))   // by the real name, as before
}

// The ids of the items in done/<lane>/ of every lane (a need is met by any lane's); a missing folder gives none
export function doneIds(root) {
  const ids = new Set()
  for (const lane of LANES) {
    try {
      for (const n of readdirSync(join(root, 'done', lane))) if (n.endsWith('.json') && !n.startsWith('.')) ids.add(n.slice(0, -5))
    } catch {}
  }
  return ids
}

// The texts of every lane's queued, later and parked items by id, for the part needs (id#N) of <files>' texts; none when none
// of them has one
export function partTexts(root, files) {
  const texts = new Map()
  if (!files.some((i) => /^Needs: item \S+#\d+ done$/m.test(i.text))) return texts
  for (const lane of LANES) {
    for (const sub of [lane, `later/${lane}`, `parked/${lane}`]) for (const i of filesIn(root, join(root, sub))) texts.set(i.name, i.text)
  }
  return texts
}

// <data> in <path> in one step: a reader never sees half of it
export function writeAtomic(path, data) {
  mkdirSync(dirname(path), { recursive: true })
  const tmp = join(dirname(path), '.' + basename(path) + '.tmp')
  writeFileSync(tmp, data)
  renameSync(tmp, path)
}

// The path under <root> of the item <id> of <lane> in <state> (queued, parked, later or done)
export function relOf(state, lane, id) {
  if (!['queued', 'parked', 'later', 'done'].includes(state)) throw new Error(`no such state: ${state}`)
  return `${state === 'queued' ? '' : state + '/'}${lane}/${id}.json`
}

// The fault of <item> as it would be written to <state> (one line), or null
function faultOf(state, item) {
  const got = checkItem(JSON.parse(toJson(item)), relOf(state, item.lane, item.id))
  return isRefused(got) ? got : null
}

// The item written to the folder of <state>; returns its path under <root>, or Refused (nothing written)
export function writeItem(root, state, item) {
  const rel = relOf(state, item.lane, item.id)
  const bad = faultOf(state, item)
  if (bad) return bad
  writeAtomic(join(root, rel), toJson(item))
  return rel
}

// The item and its prose <md> (the first of its content) written; the path of the JSON or Refused (nothing written)
export function writePair(root, state, item, md) {
  const bad = faultOf(state, item)
  if (bad) return bad
  writeAtomic(join(root, item.content[0]), md)
  return writeItem(root, state, item)
}

// The item at <fromRel> moved to the folder of <toState>, <change>(a copy of it) written: the new JSON first, the old one
// out after (never lost; when it cannot go, the new one goes and nothing moved). The .md stays. The new path or Refused (also
// when another item is there already: never written over)
export function moveItem(root, fromRel, toState, change = (i) => i) {
  const item = readItem(root, fromRel)
  if (isRefused(item)) return item
  const there = relOf(toState, item.lane, item.id)
  if (there !== fromRel && existsSync(join(root, there))) return { refused: `${there}: already there` }
  const to = writeItem(root, toState, change({ ...item }))
  if (isRefused(to) || to === fromRel) return to
  try {
    unlinkSync(join(root, fromRel))
  } catch (e) {
    rmSync(join(root, to), { force: true })         // the old one stays: nothing half-moved
    return { refused: `${fromRel}: not moved: ${String(e.message).split('\n')[0]}` }
  }
  return to
}

// The files of the pair at <rel>: its JSON and every .md it names (its steps' too)
export const filesOf = (rel, item) => [rel, ...item.content, ...item.steps.flatMap((s) => s.content ?? [])]

// The JSON at <rel> and every .md it names (its steps' too) deleted; the function that writes them back
export function deletePair(root, rel) {
  const item = readItem(root, rel)
  const had = (isRefused(item) ? [rel] : filesOf(rel, item)).filter((p) => existsSync(join(root, p)))
    .map((p) => [p, readFileSync(join(root, p))])
  for (const [p] of had) unlinkSync(join(root, p))
  return () => had.forEach(([p, data]) => writeAtomic(join(root, p), data))
}

// A function that appends a line to <log> as the queue folder's, queue.log style
export const sayTo = (log) => (line) => appendFileSync(log, `${ymdhm(new Date())} queue folder: ${line}\n`)

const told = new Map()                              // per log: the lines said already

// The same, each line once per process (any number of calls for one log share it): a fault read again every pass is
// said once
export function onceTo(log) {
  const say = sayTo(log)
  if (!told.has(log)) told.set(log, new Set())
  const seen = told.get(log)
  return (line) => {
    if (seen.has(line)) return
    seen.add(line)
    say(line)
  }
}

const REPEAT_MS = 12 * 3600000                      // the same "not queued:" line is not said again for this long

// A function that appends "not queued: <line>" to <log> (the line the board's Errors reads, lanes.ts notApplied), once for
// each line in 12 hours, whatever process says it (a sync runs in a new process each time)
export function notQueuedTo(log) {
  return (line) => {
    const text = `  not queued: ${line}`
    let lines = []
    try {
      lines = readFileSync(log, 'utf8').split('\n').slice(-300)
    } catch {}                                      // no log yet
    const said = lines.some((l) => l.slice(16).trim() === text.trim() && Date.now() - new Date(l.slice(0, 16).replace(' ', 'T')).getTime() < REPEAT_MS)
    if (!said) appendFileSync(log, `${ymdhm(new Date())} ${text}\n`)
  }
}

// The ids (file names without .item) of the old .item files in the queue folders, for a new id to keep clear of them
export function oldIds(root) {
  const ids = new Set()
  for (const folder of FOLDERS) {
    for (const lane of LANES) {
      const dir = join(root, folder + lane)
      if (existsSync(dir)) for (const n of readdirSync(dir)) if (n.endsWith('.item')) ids.add(n.slice(0, -5))
    }
  }
  return ids
}
