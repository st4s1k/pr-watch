// What an item the bug runner dropped was queued again as (the maintainer, 2026-10-13: "says bugs queued but I can't
// find them in the bug queue"): each removal in its inbox (inbox/bugs, and done/ once the change is on main: the log
// line comes first), its first line the title start it dropped, and the titles of the items that may have come with
// it: the same name first (NN-<name>.item), then those written in the same moment (inbox-apply's 10 min).
// reader/errors.ts takes the one named in the same "WORK.md: queued" line. The groom's removals (remove-groom-*) come
// with no item. Errorwatch's too (runner/ts/tools/errorwatch.mjs: --list, --clear).
import { inboxTitle } from './asks.ts'
import { splitLines, type Io } from './io.ts'

export type Requeue = { start: string; titles: string[] }
type File = { path: string; name: string; at: number }
const MOMENT_MS = 600_000                               // inbox-apply's MOMENT: written this close, the same moment
const own = (name: string) => name.replace(/^\d+-/, '').replace(/\.item$/, '')   // 02-tmux-long.item: tmux-long

// The files of <inbox> and its done/, each folder in name order
async function filesOf(io: Io, inbox: string): Promise<File[]> {
  const files: File[] = []
  const q = inbox.replace(/\/inbox(?:\/bugs)?$/, '/queue')
  const folders = [inbox, inbox + '/done', ...(q !== inbox ? [q + '/bugs', q + '/done/bugs'] : [])]
  for (const folder of folders) {
    const here = (await io.list(folder)).filter((e) => e.kind === 'file' && !e.name.startsWith('.'))
      .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0))
    files.push(...here.map((e) => ({ path: folder + '/' + e.name, name: e.name, at: e.mtimeMs })))
  }
  return files
}

// Each removal in <inbox> with the titles of its items, nearest first
export async function requeues(io: Io, inbox: string): Promise<Requeue[]> {
  const files = await filesOf(io, inbox)
  const items = files.filter((f) => f.name.endsWith('.item'))
  const found: Requeue[] = []
  for (const r of files.filter((f) => /^remove-.+\.txt$/.test(f.name) && !f.name.startsWith('remove-groom-'))) {
    const start = (splitLines((await io.read(r.path)) ?? '')[0] ?? '').trim()
    if (!start) continue
    const gap = (f: File) => Math.abs(f.at - r.at)
    const named = items.filter((f) => own(f.name) === r.name.slice(7, -4))
    const near = items.filter((f) => !named.includes(f) && gap(f) <= MOMENT_MS).sort((a, b) => gap(a) - gap(b))
    const titles: string[] = []
    for (const f of [...named, ...near]) titles.push(inboxTitle((await io.read(f.path)) ?? ''))
    found.push({ start, titles: titles.filter(Boolean) })
  }
  return found
}
