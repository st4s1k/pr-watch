// Items that ended outside the bug runner (the maintainer, 2026-10-17, on four Errors lines still saying "queued": "bug
// queued where?"): a fix landed by hand or from the cloud is a commit on origin/main whose subject is the item's title,
// "fixed in <the first release tag holding it>" or "fixed, not released yet"; an item dropped by a hand WORK.md commit
// has "dropped <title start>" in its subject. One git log per read, one tag lookup per fix found (memo).
import { out, type Io } from './io.ts'
import { filesOf } from './paths.ts'
import { plain } from './text.ts'

const key = (s: string) => plain(s.trim()).trim()
const matches = (a: string, b: string) => !!a && (a.startsWith(b) || b.startsWith(a))
const BUG_RUNNER = 'WORK.md: queued '                 // its own queue changes: errors.ts follows those

// For each title (taken at the time given), its end on main: 'fixed in vX', 'fixed, not released yet' or 'dropped'; the
// ones still going are not in the map
export async function landed(io: Io, titles: Map<string, number>): Promise<Map<string, string>> {
  const found = new Map<string, string>()
  if (!titles.size) return found
  const repo = filesOf(io).repo
  const since = new Date(Math.min(...titles.values())).toISOString()
  const log = await out(io, 'git', '-C', repo, 'log', 'origin/main', '--since=' + since, '--format=%H%x1f%ct%x1f%s')
  for (const l of log.split('\n')) {
    const [sha, ct, subject] = l.split('\x1f')
    if (!sha || !subject) continue
    const at = Number(ct) * 1000
    for (const [t, taken] of titles) {
      if (found.has(t) || at < taken) continue
      if (key(subject) === t) {
        const tag = (await out(io, 'git', '-C', repo, 'tag', '--contains', sha, '--sort=creatordate')).split('\n').find((x) => /^v\d/.test(x))
        found.set(t, tag ? 'fixed in ' + tag : 'fixed, not released yet')
      } else if (subject.startsWith('WORK.md') && !subject.startsWith(BUG_RUNNER) &&
        subject.split('dropped ').slice(1).some((p) => matches(key(p.split(';')[0]!), t))) {
        found.set(t, 'dropped')
      }
    }
  }
  return found
}

