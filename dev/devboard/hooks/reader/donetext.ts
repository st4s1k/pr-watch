// A Done row's text (the maintainer, 2026-10-29, quiz "Done rows show their text"): the item's own text from its file in
// dev/queue/done/<folder>/, found by its title, as Queue, Parked and Later rows carry theirs (`md`). No file: no `md`.
import type { ToolsDone } from '../model.ts'
import { folderFiles } from './queuefolder.ts'
import { sameTitle } from './items.ts'
import { checkItem, isRefused } from './item.ts'
import { readJson, type Io } from './io.ts'
import type { Files } from './paths.ts'

export async function withText<T extends ToolsDone>(io: Io, f: Files, folder: string, items: T[]): Promise<T[]> {
  if (!items.length) return items
  const sub = 'done/' + folder
  const texts: { title: string; md: string }[] = []
  for (const { file, md } of await folderFiles(io, f, sub)) {
    const item = checkItem(await readJson(io, f.queue + '/' + sub + '/' + file), sub + '/' + file)   // folderFiles keeps no title
    if (!isRefused(item) && md.trim()) texts.push({ title: item.title, md: md.trim() })
  }
  return items.map((x) => {
    const found = texts.find((t) => sameTitle(t.title, x.title))
    return found ? { ...x, md: found.md } : x
  })
}
