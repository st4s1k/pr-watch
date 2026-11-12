// What an item needs (its `Needs: item <id> done` lines, from item.ts's textOf). Pure: the board's queue row reads it
// (queuefolder.ts). A need is an id, or <id>#<N>: part N of that item. Twin of the board window's reader/parts.rs (`unmet`,
// `parts_of`), which the runners' pick reads (`buildable` in board-window/src/loops/lane.rs);
// runner/ts/tests/fixtures/needs-on-parts.json holds the cases both read.
import type { State } from './item.ts'

export type Known = Map<string, { title: string; state: State }>   // an id's item, where it is

export const needsOf = (text: string): string[] => [...text.matchAll(/^Needs: item (\S+) done$/gm)].map((m) => m[1]!)

// A need's item id and its part: "x#5" is { id: 'x', part: 5 }, "x" is { id: 'x' }
export const needOf = (need: string): { id: string; part?: number } => {
  const [id, n] = need.split('#')
  return n === undefined ? { id: id! } : { id: id!, part: Number(n) }
}

const NUMBERS = ['one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve']

// An item's text: the highest "Part M built" is how many parts are built; "Built in <n> parts" is how many it has
export function builtOf(text: string): { built: number; total?: number } {
  const built = Math.max(0, ...[...text.matchAll(/\bPart\s+(\d+)\s+built\b/g)].map((m) => Number(m[1])))
  const said = /\bBuilt in (\w+) parts\b/i.exec(text)?.[1]?.toLowerCase()
  const at = said === undefined ? -1 : NUMBERS.indexOf(said)
  const total = said === undefined ? undefined : /^\d+$/.test(said) ? Number(said) : at < 0 ? undefined : at + 1
  return total === undefined ? { built } : { built, total }
}

// The needs of <text> not met, as written. A need is met when its item is in <done> (ids); a part need also when the item's
// text in <texts> (queued, later or parked items by id) says that part is built. A part need beside a need of the whole item
// is left out: the whole one waits
export const unmet = (text: string, done: Set<string>, texts: Map<string, string> = new Map()): string[] => {
  const needs = needsOf(text)
  return needs.filter((need) => {
    const { id, part } = needOf(need)
    if (done.has(id)) return false
    if (part === undefined) return true
    if (needs.includes(id)) return false
    const md = texts.get(id)
    return md === undefined || builtOf(md).built < part
  })
}

// Why a part need cannot be (the item has <total> parts, none when it says so): '' when it can
export const partFault = (need: string, total: number | undefined): string => {
  const { id, part } = needOf(need)
  if (part === undefined || (total !== undefined && part <= total)) return ''
  return `needs ${need}: ${id} has ${total === undefined ? 'no parts' : `${total} parts`}`
}
