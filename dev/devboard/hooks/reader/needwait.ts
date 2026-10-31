// What an item needs (its `Needs: item <id> done` lines, from item.ts's textOf). Pure: the runners' pick
// (runner/ts/queuedir.ts) and the board's queue row share it. Needs are ids; done is any lane's done/.
import type { State } from './item.ts'

export type Known = Map<string, { title: string; state: State }>   // an id's item, where it is

export const needsOf = (text: string): string[] => [...text.matchAll(/^Needs: item (\S+) done$/gm)].map((m) => m[1]!)

// The needs of <text> not in <done> (ids)
export const unmet = (text: string, done: Set<string>): string[] => needsOf(text).filter((id) => !done.has(id))
