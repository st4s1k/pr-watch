// The queue as a folder of item files, one file per item in dev/queue/<lane>/ (the maintainer: adding one never clashes
// with a runner). The board and /progress read it in the groom's order (order.ts); dev/queue/done/<lane>/ keeps the
// finished ones, and an item's size and kind are read from its file (or its pair's JSON).
import { asRecord, readJson, type Io } from './io.ts'
import { checkItem, isRefused, textOf, type Item as ItemFile, type State } from './item.ts'
import { inboxItem, sameTitle, type Item } from './items.ts'
import { keyed, laneBy, RUNNERS, type RunnerFolder } from './lanetable.ts'
import { needOf, needsOf, unmet, type Known } from './needwait.ts'
import { order } from './order.ts'
import type { Files } from './paths.ts'

export const LANES: readonly Lane[] = RUNNERS.map((r) => r.folder)       // the runners' folders (lanetable.ts)
export type Lane = RunnerFolder
const turnKey = (lane: Lane) => laneBy('folder', lane)?.state ?? lane     // state/queue-turns.json's keys

export type Found = { id?: string; item: Item; text: string; after?: string[] }   // <after>: the ids of an unmet need (needwait.ts)

// The items in dev/queue/<sub> (<sub>: tools, parked/bugs, done/tools ...) by name: an .item file as its text, a pair
// (<id>.json and the .md it names) as the old text (textOf); a faulty pair is skipped (the runner says it in queue.log).
// <file> is the real name; <md> is a pair's .md as read (an .item file has none: its text is the old one).
export async function folderFiles(io: Io, f: Files, sub: string): Promise<{ name: string; file: string; text: string; md: string }[]> {
  const out: { name: string; file: string; text: string; md: string }[] = []
  const dir = f.queue + '/' + sub
  const pairs: { item: ItemFile; file: string; md: string }[] = []
  for (const { name: file } of await io.list(dir)) {
    if (file.startsWith('.')) continue
    if (file.endsWith('.item')) out.push({ name: file.slice(0, -5), file, text: (await io.read(dir + '/' + file)) ?? '', md: '' })
    else if (file.endsWith('.json')) {
      const item = checkItem(await readJson(io, dir + '/' + file), sub + '/' + file)
      if (!isRefused(item)) pairs.push({ item, file, md: (await io.read(f.queue + '/' + item.content[0]!)) ?? '' })
    }
  }
  for (const { item, file, md } of pairs) out.push({ name: item.id, file, text: textOf(item, md), md })
  return out.sort((a, b) => (a.file < b.file ? -1 : 1))     // by the real name, as before
}

// Every item by id, in any lane and any state (the folders of the queue, parked, later and done): its title and where it is.
// JSON only: the .md is never read.
async function known(io: Io, f: Files): Promise<Known> {
  const all: Known = new Map()
  const states: [string, State][] = [['', 'queued'], ['parked/', 'parked'], ['later/', 'later'], ['done/', 'done']]
  for (const lane of LANES) {
    for (const [dir, state] of states) {
      const sub = dir + lane
      for (const { name } of await io.list(f.queue + '/' + sub)) {
        if (!name.endsWith('.json') || name.startsWith('.')) continue
        const item = checkItem(await readJson(io, f.queue + '/' + sub + '/' + name), sub + '/' + name)
        if (!isRefused(item) && all.get(item.id)?.state !== 'done') all.set(item.id, { title: item.title, state })   // done wins, as the runners' doneIds
      }
    }
  }
  return all
}

// The texts of every lane's queued, later and parked items by id: what a part need (id#N) reads
async function partTexts(io: Io, f: Files): Promise<Map<string, string>> {
  const texts = new Map<string, string>()
  for (const lane of LANES) {
    for (const sub of [lane, 'later/' + lane, 'parked/' + lane]) for (const x of await folderFiles(io, f, sub)) texts.set(x.name, x.text)
  }
  return texts
}

// The lane's items, each with its own file's text, in the list's order; none when its folder has no item. A file
// whose bold title never closes is skipped (the runner cannot read it either).
export async function folderItems(io: Io, f: Files, lane: Lane): Promise<Found[]> {
  const files = await folderFiles(io, f, lane)
  const texts = files.map((x) => x.text)
  const turn = Number(keyed(asRecord(await readJson(io, f.at('queue-turns.json'))), turnKey(lane))) || 0
  const found: Found[] = []
  const all = texts.some((t) => needsOf(t).length > 0) ? await known(io, f) : null   // a lane with no needs reads nothing more
  const done = new Set([...(all ?? [])].filter(([, k]) => k.state === 'done').map(([id]) => id))
  const parts = texts.some((t) => needsOf(t).some((n) => n.includes('#'))) ? await partTexts(io, f) : new Map<string, string>()
  for (const i of order(texts.map((t) => t.split('\n')), turn, io.now)) {
    const item = inboxItem(texts[i]!)
    if (!item) continue
    const ids = all ? [...new Set(unmet(texts[i]!, done, parts).map((n) => needOf(n).id))] : []
    found.push({ id: files[i]!.name, item, text: texts[i]!, ...(ids.length > 0 ? { after: ids } : {}) })
  }
  return found
}

// The text of the item file titled <title>, in dev/queue/<lane>/ then dev/queue/done/<lane>/ of the first lane that has it;
// null when none does
export async function folderText(io: Io, f: Files, title: string, lanes: readonly Lane[] = LANES): Promise<string | null> {
  for (const lane of lanes) {
    for (const sub of [lane, 'done/' + lane]) {
      for (const { text } of await folderFiles(io, f, sub)) {
        const item = inboxItem(text)
        if (item && sameTitle(item.title, title)) return text
      }
    }
  }
  return null
}

// An item's size and kind from its file (folderText); null when no file has it, or it has no tag
export async function itemTag(io: Io, f: Files, title: string, lanes: readonly Lane[] = LANES) {
  const text = await folderText(io, f, title, lanes)
  const item = text === null ? null : inboxItem(text)
  return item?.size ? { size: item.size, kind: item.kind } : null
}
