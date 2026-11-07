// How many builders a lane has, and which item each holds (the Refactor lane builds two at once; the maintainer,
// 2026-11-03: "go with A"). Pure: the files are read in the world (buildworld.mjs, control.ts).
import { sameTitle } from '../../devboard/hooks/reader/items.ts'
import { REFACTOR2 } from '../../devboard/hooks/reader/watchlanes.ts'
import { REFACTOR2 as REFACTOR2_TAG } from '../../devboard/hooks/reader/lanes.ts'

export { REFACTOR2 }                                   // the second Refactor builder's tmux session
export { REFACTOR2_TAG }                               // its queue.log tag, the board reader's twin

// The lane's builders: state/sessions.json says {"refactor": {"builders": 1}} to turn the second off; else refactor 2, others 1
export function buildersOf(sessionsText: string, lane: string): number {
  if (lane !== 'refactor') return 1
  try {
    const n = JSON.parse(sessionsText)?.refactor?.builders
    return n === 1 ? 1 : 2
  } catch {
    return 2
  }
}

// The other builder holds <title>: its list in <record> ({"1": [titles], "2": [titles]}) has it; a pair or a part
// ("A · B") counts by each of its pieces
export function takenBy(record: Record<string, unknown>, me: string, title: string): boolean {
  const pieces = title.split(' · ')
  return Object.entries(record).some(([who, list]) => who !== me && Array.isArray(list) &&
    list.some((held) => String(held).split(' · ').some((h) => pieces.some((p) => sameTitle(h, p)))))
}
