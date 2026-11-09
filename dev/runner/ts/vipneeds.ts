// A VIP waits for what it needs, and what it needs counts as VIP too (the maintainer, 2026-11-03: "if an item has
// dependecies, and becomes vip, it's deps become vip, and their deps become vip and so on"). Worked out when the queue is
// read, never written as marks. Pure: the texts of the queued items of every lane come in.
import { builtOf, needOf, needsOf } from '../../devboard/hooks/reader/needwait.ts'

// A part need (x#6) lifts x only while part 6 is unbuilt.
// The ids a list of marked ids counts as VIP, in build order: each one's needs (not done) come before it, in need order.
// <texts>: a queued item's text by id. A need that is not queued (or a loop of needs) is passed over.
export function lifted(marked: string[], texts: Map<string, string>, done: Set<string>): string[] {
  const out: string[] = []
  const seen = new Set<string>()
  const visit = (id: string) => {
    if (seen.has(id) || done.has(id) || !texts.has(id)) return
    seen.add(id)
    for (const need of needsOf(texts.get(id)!)) {
      const { id: of, part } = needOf(need)
      const built = part !== undefined && texts.has(of) && builtOf(texts.get(of)!).built >= part   // that part is built: no lift
      if (!built) visit(of)
    }
    out.push(id)
  }
  marked.forEach(visit)
  return out
}
