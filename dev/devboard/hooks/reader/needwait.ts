// What an item needs (its `Needs: item <id> done` lines, from item.ts's textOf) and the words for one that waits. Pure:
// the runners' pick (runner/ts/queuedir.ts) and the board's queue row share it. Needs are ids; done is any lane's done/.
import type { State } from './item.ts'

export type Known = Map<string, { title: string; state: State }>   // an id's item, where it is

export const needsOf = (text: string): string[] => [...text.matchAll(/^Needs: item (\S+) done$/gm)].map((m) => m[1]!)

// The needs of <text> not in <done> (ids)
export const unmet = (text: string, done: Set<string>): string[] => needsOf(text).filter((id) => !done.has(id))

// "waits for <title>", a need in later/ or nowhere "<title or id>: not in the queue"; the parts joined by " · "
export function waitWords(ids: string[], known: Known): string {
  const parts = ids.map((id) => {
    const got = known.get(id)
    return got && (got.state === 'queued' || got.state === 'parked') ? got.title : `${got?.title ?? id}: not in the queue`
  })
  return 'waits for ' + parts.join(' · ')
}
