// Git merge driver for pr-watch's WORK.md when the two runners' items meet (run-queue.sh: the feature runner changes
// the Queue, the bug runner the Bugs): run-queue.sh workmd-merge %O %A %B (tools/workmd-merge.mjs). Section by section
// ("## " headers): the side that changed a section gives it; both the same: that; both differently: git merge-file on
// the whole file, as without this driver (exit 1 on a conflict); but "## In progress" both changed: each runner's Next
// line from the side that changed it (nextline.ts). The result goes to %A. Pure: the files come in as their texts.
import { merge } from './nextline.ts'

export type Section = [header: string, text: string]

// The sections in order; the part before the first "## " has header ""
export const sections = (text: string): Section[] => text.split(/^(?=## )/m).filter(Boolean)
  .map((p) => [p.startsWith('## ') ? p.split('\n', 1)[0]! : '', p])

// WORK.md merged from its three versions, as %A gets it; null: both sides changed a section differently, git
// merge-file settles the whole file
export function mergeWork(baseText: string, oursText: string, theirsText: string): string | null {
  const base = new Map(sections(baseText))
  const ours = new Map(sections(oursText))
  const theirs = new Map(sections(theirsText))
  const order = sections(oursText).map(([h]) => h)
  const prev = sections(theirsText).map(([h]) => h)
  for (const h of prev) {                            // a section only the other side has: after its neighbour there
    if (order.includes(h) || base.has(h)) continue
    const before = prev.slice(0, prev.indexOf(h)).reverse().find((x) => order.includes(x))
    order.splice(before !== undefined ? order.indexOf(before) + 1 : 0, 0, h)
  }
  const out: string[] = []
  for (const h of order) {
    const [b, o, t] = [base.get(h) ?? null, ours.get(h) ?? null, theirs.get(h) ?? null]
    let part: string | null
    if (o === t || t === b) part = o
    else if (o === b) part = t
    else {                                           // "## In progress": each runner's Next line (nextline.ts)
      part = h === '## In progress' ? merge(b, o, t) : null
      if (part === null) return null
    }
    if (part !== null) out.push(part)
  }
  return out.join('')
}
