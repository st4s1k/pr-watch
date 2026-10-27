// The queue's item files, read and written for real (runner/ts/item.ts says what an item is): the JSON of an item in its
// state's folder under dev/queue (<lane>/<id>.json, parked|later|done/<lane>/<id>.json), its prose in items/<id>.md.
// Not read by the runners yet.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { checkItem, isRefused, LANES, orphans, toJson } from './item.ts'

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
