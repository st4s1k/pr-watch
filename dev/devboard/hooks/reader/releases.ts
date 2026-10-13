// The releases in queue.log and what each shipped: the commit subjects from the tag before it, read from git once per
// tag's commit and kept in state/.progress-releases-2.json (a released tag never changes; 2026-10-06: two git calls per
// release on every read were 40 of a read's 58 commands). Main's own line only (--first-parent), and none that touch
// only dev/ or plugins/: the move of the tools and the ticket board into pr-watch merged their whole history in, and
// v1.170.6's notification named all 562 of their old commits (the maintainer, 2026-10-13: "wtf is that last
// notification"). The "-2" file: the subjects kept the old way are read again.
import type { Release } from '../model.ts'
import { stamp, when } from './clock.ts'
import { asRecord, out, readJson, replace, type Io } from './io.ts'
import { filesOf } from './paths.ts'
import { after, title } from './text.ts'

export type Subjects = (tag: string) => Promise<string[]>

// One read's subjects: the kept ones, each new tag's read once and kept
export function subjectsOf(io: Io): Subjects {
  const f = filesOf(io)
  const file = f.at('.progress-releases-2.json')
  let kept: Promise<{ shas: Record<string, string[]>; tags: Map<string, string> }> | null = null
  const load = async () => {
    const shas = asRecord(await readJson(io, file)) as Record<string, string[]>
    const refs = await out(io, 'git', '-C', f.repo, 'for-each-ref', 'refs/tags', '--format=%(refname:short) %(objectname)')
    const tags = new Map(refs.split('\n').filter((l) => l.includes(' ')).map((l) => [l.slice(0, l.indexOf(' ')), after(l, ' ')] as const))
    return { shas, tags }
  }
  return async (tag) => {
    kept ||= load()
    const { shas, tags } = await kept
    const sha = tags.get(tag)
    if (!sha) return []
    if (!Array.isArray(shas[sha])) {
      const prev = await out(io, 'git', '-C', f.repo, 'describe', '--tags', '--abbrev=0', tag + '^')
      shas[sha] = (await out(io, 'git', '-C', f.repo, 'log', '--first-parent', '--format=%s', prev + '..' + tag, '--', '.',
        ':(exclude)dev', ':(exclude)plugins')).split('\n').filter(Boolean)
      await replace(io, file, JSON.stringify(shas))
    }
    return shas[sha]!
  }
}

const SKIP = ['Release ', 'WORK.md:', 'Skills: edits', 'Merge ']

// The releases of these "released vX" lines, each with what it shipped
export async function releases(io: Io, subjects: Subjects, lines: string[]): Promise<Release[]> {
  const out: Release[] = []
  for (const l of lines) {
    const tag = after(l, 'released ').trim()
    const titles = (await subjects(tag)).filter((s) => !SKIP.some((p) => s.startsWith(p))).map(title)
    const at = stamp(l)!
    out.push({ tag, time: l.slice(11, 16), when: when(at, io.now), titles, at: at.getTime(),
      minutes: Math.round((io.now.getTime() - at.getTime()) / 60000) })
  }
  return out
}
