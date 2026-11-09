// A lane's queue as a folder of item files (dev/queue/<lane>/, queuedir.mjs): which file goes first, which one
// the runner cannot read, which are new. The order is the board's (reader/order.ts), the same code for the runner's pick
// and the board's list. Pure: the world reads the files.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { noDots, titleOf, words } from '../../devboard/hooks/reader/item.ts'
import { unmet } from '../../devboard/hooks/reader/needwait.ts'
import { inboxItem } from '../../devboard/hooks/reader/items.ts'
import { order } from '../../devboard/hooks/reader/order.ts'

export type ItemFile = { name: string; text: string }   // a file's name and its text
export type First = { name: string; title: string; text: string }

export { noDots, titleOf }                          // read in devboard/hooks/reader/item.ts, which the board shares

// The first file by the queue rule (<turn>: the lane's saved slot of the six, <now> for the 3-day jump), with its title
// and its whole text on one line (what the runner counts its builds by); a file it cannot read is passed over; null
// when no file can be read. A file with a need not in <done> (ids in any lane's done/) is passed over too; a part need (id#N) is met by <texts> too (item texts by id).
export function firstOf(files: ItemFile[], turn: number, now: Date, done = new Set<string>(), texts = new Map<string, string>()): First | null {
  const readable = files.filter((f) => inboxItem(f.text) && unmet(f.text, done, texts).length === 0)
  const [at] = order(readable.map((f) => f.text.split('\n')), turn, now)
  const file = at === undefined ? undefined : readable[at]
  return file ? { name: file.name, title: titleOf(file.text), text: words(file.text) } : null
}

// The names of the files whose whole title is <title> (its full stop or not), never one that only starts so
export const exactNames = (files: ItemFile[], title: string) =>
  files.filter((f) => noDots(titleOf(f.text)) === noDots(title)).map((f) => f.name)

// The name of the first file whose bold title never closes (the runner cannot read it); '' when each reads
export const unreadable = (files: ItemFile[]) => files.find((f) => !inboxItem(f.text))?.name ?? ''

// The files not in <seen>: the items added since the last look
export const added = (files: ItemFile[], seen: string[]) => files.filter((f) => !seen.includes(f.name))

const PARKED = /\n*Parked: [^\n]*\s*$/             // the line parkedText adds

// An item's text kept as parked: "Parked: <time> · <why>" at its end
export const parkedText = (text: string, why: string, now: Date) =>
  `${text.replace(/\s+$/, '')}\nParked: ${ymdhm(now)} · ${why}`

// A parked item's text as it was queued: the Parked line off
export const unparkedText = (text: string) => text.replace(PARKED, '')

// A why that says the item shipped, is done, its test passes on main, it lives on in another one (a merge, a fold, a
// remove+add in one commit, the move-outs re-planned) or it was brought back ("fixed" counts only as the first word: "not fixed" and "never shipped" stay cut): the file leaves the queue outright, git
// on `queue` keeps its text
const REPLACED = /queued in the same commit|merged in the|merged into|folded into|move-out items dropped|re-planned|^unparked\b|passes on main|passes in|done, no session|^done\b|^fixed\b|\bbuilt (?:as|in [0-9a-f])\b|^built\b|(?<!drops a |\(|never |not )\bshipped\b|^in [0-9a-f]{7,40}\b/i

export const isReplaced = (why: string) => REPLACED.test(why)

// The why of a cut item as its Parked line carries it: "cut: <why>"
export const cutWhy = (why: string) => (why.startsWith('cut: ') ? why : 'cut: ' + why)
