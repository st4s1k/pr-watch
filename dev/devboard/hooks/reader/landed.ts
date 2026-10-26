// Items that ended outside the bug runner (the maintainer, 2026-10-17, on four Errors lines still saying "queued": "bug
// queued where?"): a fix landed by hand or from the cloud is a commit on origin/main whose subject is the item's title,
// or, under another title, whose message names the item's error record ("Error 1247a2c96ec2": the maintainer,
// 2026-10-19, "are these always here?"): "fixed in <the first release tag holding it>" or "fixed, not released yet".
// An item dropped by a hand WORK.md commit has "dropped <title start>" in its subject; one still queued but gone from
// main's WORK.md and the inboxes, by title and by record, was dropped too. One git log and one WORK.md read per read,
// one tag lookup per fix found.
import { exists, out, type Io } from './io.ts'
import { filesOf } from './paths.ts'
import { plain, titlePattern } from './text.ts'

// A followed title: when it was taken, the error records it came from, and whether it is still only queued
export type Open = { taken: number; ids: string[]; queued: boolean }

const key = (s: string) => plain(s.trim()).trim()
const matches = (a: string, b: string) => !!a && (a.startsWith(b) || b.startsWith(a))
const names = (text: string, id: string) => new RegExp(`(^|[^0-9a-f])${id}([^0-9a-f]|$)`).test(text)   // the whole id
const BUG_RUNNER = 'WORK.md: queued '                 // its own queue changes: errors.ts follows those

// For each followed title, its end on main: 'fixed in vX', 'fixed, not released yet' or 'dropped'; the ones still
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
    const hand = subject.startsWith('WORK.md')
    for (const [t, o] of titles) {
      if (found.has(t) || at < o.taken) continue
      if (key(subject) === t || (!hand && o.ids.some((id) => names(subject + '\n' + (body ?? ''), id)))) {
        const tag = (await out(io, 'git', '-C', repo, 'tag', '--contains', sha, '--sort=creatordate')).split('\n').find((x) => /^v\d/.test(x))
        found.set(t, tag ? 'fixed in ' + tag : 'fixed, not released yet')
      } else if (hand && !subject.startsWith(BUG_RUNNER) &&
        subject.split('dropped ').slice(1).some((p) => matches(key(p.split(';')[0]!), t))) {
        found.set(t, 'dropped')
      }
    }
  }
  for (const t of await gone(io, [...titles].filter(([t, o]) => o.queued && !found.has(t)))) found.set(t, 'dropped')
  return found
}

// The queued titles neither main's WORK.md nor an inbox item holds, by title or by error record; none when main's
// WORK.md cannot be read
async function gone(io: Io, queued: [string, Open][]): Promise<string[]> {
  if (!queued.length) return []
  const f = filesOf(io)
  const work = await out(io, 'git', '-C', f.repo, 'show', 'origin/main:WORK.md')
  if (!work && !(await exists(io, f.queue + '/migrated-bugs.txt'))) return []
  const texts = [work]
  for (const inbox of [f.inbox, f.bugsInbox, ...['app', 'bugs', 'tools', 'parked/tools'].map((lane) => f.queue + '/' + lane)]) {
    for (const e of await io.list(inbox)) if (e.kind === 'file' && e.name.endsWith('.item')) texts.push((await io.read(inbox + '/' + e.name)) ?? '')
  }
  const all = texts.join('\n')
  return queued.filter(([t, o]) => !new RegExp(titlePattern(t)).test(all) && !o.ids.some((id) => names(all, id))).map(([t]) => t)
}
