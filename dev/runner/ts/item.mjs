// The queue's item files, read and written for real (devboard/hooks/reader/item.ts says what an item is): the JSON of an
// item in its state's folder under dev/queue (<lane>/<id>.json, parked|later|done/<lane>/<id>.json), its prose in
// items/<id>.md. The runners read both forms, the old .item too (filesIn); the moves take a pair; new items are still
// .item (part 2b2).
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, unlinkSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, relative } from 'node:path'
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { checkItem, isRefused, LANES, orphans, textOf, toJson } from '../../devboard/hooks/reader/item.ts'

const FOLDERS = ['', 'parked/', 'later/', 'done/']      // the state's folder before the lane: queued has none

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

// The pair at <rel> as the old .item text: { name: its id, text } or { refused }; the .md missing reads as no prose
export function fileOf(root, rel) {
  const item = readItem(root, rel)
  if (isRefused(item)) return item
  let md = ''
  try {
    md = readFileSync(join(root, item.content[0]), 'utf8')
  } catch {}                                        // no .md: the orphan check says it
  return { name: item.id, text: textOf(item, md) }
}

// [{ name, text, file }] of the items in folder <where> by file name, the old .item files and the pairs (<id>.json) both: the
// name has no extension, the text is the file's (a pair's rebuilt), <file> is the file's real name. A pair is read only
// under <root> (the queue folder); a faulty one is skipped and <refuse>(its line) is called.
export function filesIn(root, where, refuse = () => {}) {
  let names
  try {
    names = readdirSync(where).filter((n) => /\.(item|json)$/.test(n) && !n.startsWith('.')).sort()
  } catch {
    return []
  }
  const rel = relative(root, where)
  const found = []
  for (const file of names) {
    if (file.endsWith('.item')) {
      try {
        found.push({ name: file.slice(0, -5), text: readFileSync(join(where, file), 'utf8'), file })
      } catch {}                                    // moved away since the listing: not there
    } else if (!rel.startsWith('..')) {
      const got = fileOf(root, rel ? `${rel}/${file}` : file)
      if (isRefused(got)) refuse(got.refused)
      else found.push({ ...got, file })
    }
  }
  return found.sort((a, b) => (a.file < b.file ? -1 : 1))   // by the real name, as before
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
// out after (never lost). The .md stays. The new path or Refused (also when another item is there already: never written over)
export function moveItem(root, fromRel, toState, change = (i) => i) {
  const item = readItem(root, fromRel)
  if (isRefused(item)) return item
  const there = relOf(toState, item.lane, item.id)
  if (there !== fromRel && existsSync(join(root, there))) return { refused: `${there}: already there` }
  const to = writeItem(root, toState, change({ ...item }))
  if (!isRefused(to) && to !== fromRel) unlinkSync(join(root, fromRel))
  return to
}

// The JSON at <rel> and every .md it names (its steps' too) deleted; the function that writes them back
export function deletePair(root, rel) {
  const item = readItem(root, rel)
  const named = isRefused(item) ? [] : [...item.content, ...item.steps.flatMap((s) => s.content ?? [])]
  const had = [rel, ...named].filter((p) => existsSync(join(root, p))).map((p) => [p, readFileSync(join(root, p))])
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

// Every item of every lane and state, the faults of those it refused, and the orphans: { items: [{ rel, item }], refused,
// orphans }
export function readAll(root) {
  const items = []
  const refused = []
  for (const folder of FOLDERS) {
    for (const lane of LANES) {
      const dir = join(root, folder + lane)
      if (!existsSync(dir)) continue
      for (const name of readdirSync(dir).filter((n) => n.endsWith('.json')).sort()) {
        const rel = `${folder}${lane}/${name}`
        const got = readItem(root, rel)
        if (isRefused(got)) refused.push(got.refused)
        else items.push({ rel, item: got })
      }
    }
  }
  const folder = join(root, 'items')
  const mds = existsSync(folder) ? readdirSync(folder, { recursive: true }).filter((n) => n.endsWith('.md')).map((n) => 'items/' + n) : []
  return { items, refused, orphans: orphans(items, mds.sort()) }
}
