// Items that ended outside the bug runner (the maintainer, 2026-10-17, on four Errors lines still saying "queued": "bug
// queued where?"): a fix landed by hand or from the cloud is a commit on origin/main whose subject is the item's title,
// or, under another title, whose message names the item's error record ("Error 1247a2c96ec2": the maintainer,
// 2026-10-19, "are these always here?"): "fixed in <the first release tag holding it>" or "fixed, not released yet".
// An item still queued but gone from the item files (the inboxes, dev/queue/<lane>/ and parked/, pairs too), by title and by
// record, was dropped. One git log and one read of the item files per read, one tag lookup per fix found.
import { exists, out, type Io } from './io.ts'
import { filesOf } from './paths.ts'
import { folderFiles } from './queuefolder.ts'
import { plain, titlePattern } from './text.ts'

// A followed title: when it was taken, the error records it came from, and whether it is still only queued
export type Open = { taken: number; ids: string[]; queued: boolean }

const key = (s: string) => plain(s.trim()).trim()
const names = (text: string, id: string) => new RegExp(`(^|[^0-9a-f])${id}([^0-9a-f]|$)`).test(text)   // the whole id

// For each followed title, its end: 'fixed in vX', 'fixed, not released yet' or 'dropped'; the ones still
// going are not in the map
export async function landed(io: Io, titles: Map<string, Open>): Promise<Map<string, string>> {
  const found = new Map<string, string>()
  if (!titles.size) return found
  const repo = filesOf(io).repo
  const since = new Date(Math.min(...[...titles.values()].map((o) => o.taken))).toISOString()
  const log = await out(io, 'git', '-C', repo, 'log', 'origin/main', '--since=' + since, '--format=%H%x1f%ct%x1f%s%x1f%b%x1e')
  for (const c of log.split('\x1e')) {
    const [sha, ct, subject, body] = c.trim().split('\x1f')
    if (!sha || !subject) continue
    const at = Number(ct) * 1000
    for (const [t, o] of titles) {
      if (found.has(t) || at < o.taken) continue
      if (key(subject) === t || (o.ids.some((id) => names(subject + '\n' + (body ?? ''), id)))) {
        const tag = (await out(io, 'git', '-C', repo, 'tag', '--contains', sha, '--sort=creatordate')).split('\n').find((x) => /^v\d/.test(x))
        found.set(t, tag ? 'fixed in ' + tag : 'fixed, not released yet')
      }
    }
  }
  for (const t of await gone(io, [...titles].filter(([t, o]) => o.queued && !found.has(t)))) found.set(t, 'dropped')
  return found
}

// The queued titles no item file holds, by title or by error record; none before the bug folder is in use
async function gone(io: Io, queued: [string, Open][]): Promise<string[]> {
  if (!queued.length) return []
  const f = filesOf(io)
  if (!(await exists(io, f.queue + '/migrated-bugs.txt'))) return []
  const texts: string[] = []
  for (const inbox of [f.inbox, f.bugsInbox]) {
    for (const e of await io.list(inbox)) if (e.kind === 'file' && e.name.endsWith('.item')) texts.push((await io.read(inbox + '/' + e.name)) ?? '')
  }
  for (const lane of ['app', 'bugs', 'tools', 'tests', 'parked/app', 'parked/bugs', 'parked/tools', 'parked/tests']) {
    texts.push(...(await folderFiles(io, f, lane)).map((x) => x.text))      // the .item files and the pairs
  }
  const all = texts.join('\n')
  return queued.filter(([t, o]) => !new RegExp(titlePattern(t)).test(all) && !o.ids.some((id) => names(all, id))).map(([t]) => t)
}
