// The queue's item files, read and written for real (devboard/hooks/reader/item.ts says what an item is): the JSON of an
// item in its state's folder under dev/queue (<lane>/<id>.json, parked|later|done/<lane>/<id>.json), its prose in
// items/<id>.md. The runners read both forms, the old .item too (filesIn); nothing writes a pair yet.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, relative } from 'node:path'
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

// The item written to the folder of <state> (queued, parked, later or done); returns its path under <root>
export function writeItem(root, state, item) {
  if (!['queued', 'parked', 'later', 'done'].includes(state)) throw new Error(`no such state: ${state}`)
  const rel = `${state === 'queued' ? '' : state + '/'}${item.lane}/${item.id}.json`
  mkdirSync(dirname(join(root, rel)), { recursive: true })
  writeFileSync(join(root, rel), toJson(item))
  return rel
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
