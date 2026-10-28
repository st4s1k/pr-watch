// The queue as a folder of item files, one file per item in dev/queue/<lane>/ (the maintainer: adding one never clashes
// with a runner). The board and /progress read it in the groom's order (order.ts); dev/queue/done/<lane>/ keeps the
// finished ones, and an item's size and kind are read from its file (or its pair's JSON).
import { asRecord, exists, readJson, type Io } from './io.ts'
import { checkItem, isRefused, textOf, type Item as ItemFile } from './item.ts'
import { inboxItem, sameTitle, type Item } from './items.ts'
import { order } from './order.ts'
import type { Files } from './paths.ts'

export const LANES = ['app', 'bugs', 'tools', 'tests'] as const
export type Lane = (typeof LANES)[number]
const TURN: Record<Lane, string> = { app: 'queue', bugs: 'bugs', tools: 'tools', tests: 'testfix' }   // state/queue-turns.json's keys

export type Found = { item: Item; text: string }

// The items in dev/queue/<sub> (<sub>: tools, parked/bugs, done/tools ...) by name: an .item file as its text, a pair
// (<id>.json and the .md it names) as the old text (textOf); a faulty pair is skipped (the runner says it in queue.log).
// <file> is the real name.
export async function folderFiles(io: Io, f: Files, sub: string): Promise<{ name: string; file: string; text: string }[]> {
  const out: { name: string; file: string; text: string }[] = []
  const dir = f.queue + '/' + sub
  const pairs: { item: ItemFile; file: string; md: string }[] = []
  for (const { name: file } of await io.list(dir)) {
    if (file.startsWith('.')) continue
    if (file.endsWith('.item')) out.push({ name: file.slice(0, -5), file, text: (await io.read(dir + '/' + file)) ?? '' })
    else if (file.endsWith('.json')) {
      const item = checkItem(await readJson(io, dir + '/' + file), sub + '/' + file)
      if (!isRefused(item)) pairs.push({ item, file, md: (await io.read(f.queue + '/' + item.content[0]!)) ?? '' })
    }
  }
  const titles = new Map(pairs.map((p) => [p.item.id, p.item.title]))   // a need whose item is here: Pinned: after its title
  for (const { item, file, md } of pairs) out.push({ name: item.id, file, text: textOf(item, md, (id) => titles.get(id)) })
  return out.sort((a, b) => (a.file < b.file ? -1 : 1))     // by the real name, as before
}

// The lane's items, each with its own file's text, in the list's order; null when its folder has no item. A file
// whose bold title never closes is skipped, as a list's item is (the runner cannot read it either).
export async function folderItems(io: Io, f: Files, lane: Lane): Promise<Found[] | null> {
  const files = await folderFiles(io, f, lane)
  if (!files.length) return (await exists(io, f.queue + '/migrated-' + lane + '.txt')) ? [] : null
  const texts = files.map((x) => x.text)
  const turn = Number(asRecord(await readJson(io, f.at('queue-turns.json')))[TURN[lane]]) || 0
  const found: Found[] = []
  for (const i of order(texts.map((t) => t.split('\n')), turn, io.now)) {
    const item = inboxItem(texts[i]!)
    if (item) found.push({ item, text: texts[i]! })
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
