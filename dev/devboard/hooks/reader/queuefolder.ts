// The queue as a folder of item files, one file per item in dev/queue/<lane>/ (the maintainer: adding one never clashes
// with a runner). The board and /progress read it in the groom's order (order.ts); dev/queue/done/<lane>/ keeps the
// finished ones, and an item's size and kind are read from its file.
import { asRecord, exists, readJson, type Io } from './io.ts'
import { inboxItem, sameTitle, type Item } from './items.ts'
import { order } from './order.ts'
import type { Files } from './paths.ts'

export const LANES = ['app', 'bugs', 'tools', 'tests'] as const
export type Lane = (typeof LANES)[number]
const TURN: Record<Lane, string> = { app: 'queue', bugs: 'bugs', tools: 'tools', tests: 'testfix' }   // state/queue-turns.json's keys

export type Found = { item: Item; text: string }

// The lane's items, each with its own file's text, in the list's order; null when its folder has no .item file. A file
// whose bold title never closes is skipped, as a list's item is (the runner cannot read it either).
export async function folderItems(io: Io, f: Files, lane: Lane): Promise<Found[] | null> {
  const names = (await io.list(f.queue + '/' + lane)).map((e) => e.name).filter((n) => n.endsWith('.item') && !n.startsWith('.')).sort((a, b) => Number(a > b) - Number(a < b))
  if (!names.length) return (await exists(io, f.queue + '/migrated-' + lane + '.txt')) ? [] : null
  const texts: string[] = []
  for (const name of names) texts.push((await io.read(f.queue + '/' + lane + '/' + name)) ?? '')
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
    for (const dir of [f.queue + '/' + lane, f.queue + '/done/' + lane]) {
      for (const e of await io.list(dir)) {
        if (!e.name.endsWith('.item') || e.name.startsWith('.')) continue
        const text = (await io.read(dir + '/' + e.name)) ?? ''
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
