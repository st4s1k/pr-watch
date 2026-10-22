// runner/groom.py's order, kept the same until part 3 removes groom.py's list sort (test_order_parity.py checks both).
// The order of a list's items: an item Pinned first at the top; one Pinned (right) after "<title>" right after that
// item; another Pinned item and one with no *(size · kind)* tag where it is; the rest by turns over size (S S S M M L,
// from the lane's saved turn; a size with no item passes its turn on; XL takes L's), in a size by kind, then the
// oldest Queued, the move-outs last; an item queued over 3 days ago goes right after the pinned ones, oldest first.
// An item is its lines (`blocks[i]`); the answer is the indexes in the new order.
import { TAG } from './items.ts'
import { BOLD, plain } from './text.ts'

export const KINDS = ['bug', 'behaviour', 'feature', 'docs', 'polish']
export const CYCLE = 'SSSMML'                                     // the turns over size
export const NEXT: Record<string, string> = { S: 'M', M: 'L', L: 'S' }   // a size with no item passes its turn on
export const JUMP = 72 * 3600 * 1000                              // ms: an item queued longer ago goes next
const PIN = /Pinned:\s*(\w*)/
const AFTER = /Pinned:\s*(?:right\s+)?after\s+["“]([^"”]+)["”]/i
const QUEUED = /^\s*Queued:\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2})/m   // an item's "Queued: <local time>" line (queuefile.QUEUED)

type Rank = [boolean, number]

// (a move-out, kind) of an item's text, the order inside a size, smaller first; null with no tag or an unknown kind
export function rank(text: string): Rank | null {
  const m = TAG.exec(text)
  if (!m || !KINDS.includes(m[2]!)) return null
  return [text.trimStart().replace(/^\d+\. /, '').startsWith('**Move-out:'), KINDS.indexOf(m[2]!)]
}

// The size whose turn an item takes: S, M or L (XL takes L's)
export const bucket = (text: string) => {
  const size = TAG.exec(text)![1]!
  return size === 'XL' ? 'L' : size
}

// When an item was queued (local time, ms), from its "Queued:" line; null with none, or not a date
export function queued(text: string): number | null {
  const m = QUEUED.exec(text)
  if (!m) return null
  const [y, mo, d, h, mi] = m[1]!.split(/[- :]/).map(Number) as [number, number, number, number, number]
  const at = new Date(y, mo - 1, d, h, mi)
  return at.getMonth() === mo - 1 && at.getDate() === d && at.getHours() === h ? at.getTime() : null
}

// True for an item queued more than JUMP before <now>
export const overdue = (text: string, now: Date) => {
  const at = queued(text)
  return at !== null && at < now.getTime() - JUMP
}

type Pin = ['first' | 'here' | null, null] | ['after', string]

// How an item is pinned: first, after "<title>", anywhere else ('here'), or not
export function pin(block: string[]): Pin {
  const text = block.join('\n')
  const m = PIN.exec(text)
  if (!m) return [null, null]
  const after = AFTER.exec(text)
  return m[1]!.toLowerCase() === 'first' ? ['first', null] : after ? ['after', after[1]!] : ['here', null]
}

// An item's bold title, numbered, bulleted or neither
const bold = (block: string[]) => (block[0] ? new RegExp(BOLD).exec(block[0])?.[1] ?? '' : '')

// The indexes of the blocks the turns place: not pinned, and with a size and kind the rule knows
export const plainIdx = (blocks: string[][]) =>
  blocks.map((_, i) => i).filter((i) => pin(blocks[i]!)[0] === null && rank(blocks[i]!.join('\n')) !== null)

// Tuples compared one part at a time
function cmp(a: number[], b: number[]) {
  const k = a.findIndex((x, i) => x !== b[i])
  return k < 0 ? 0 : a[k]! - b[k]!
}

// (the 3-day items, the others) of the indexes the turns place: the 3-day ones oldest first; the others by the turns
// from slot <turn>: each size's items in its order, the slot's size next, an empty size passing its turn on
export function laid(blocks: string[][], idx: number[], turn: number, now: Date) {
  const text = (i: number) => blocks[i]!.join('\n')
  const stamp = (i: number) => queued(text(i)) ?? -Infinity      // an item with no stamp is older than any with one
  const jumped = idx.filter((i) => overdue(text(i), now)).sort((a, b) => stamp(a) - stamp(b) || a - b)
  const key = (i: number) => { const [move, kind] = rank(text(i))!; return [Number(move), kind] }
  const sizes: Record<string, number[]> = {}
  for (const s of 'SML') {
    sizes[s] = idx.filter((i) => !jumped.includes(i) && bucket(text(i)) === s)
      .sort((a, b) => cmp(key(a), key(b)) || (stamp(a) < stamp(b) ? -1 : stamp(a) > stamp(b) ? 1 : 0) || a - b)
  }
  const turned: number[] = []
  let slot = turn
  while (Object.values(sizes).some((l) => l.length)) {
    let size = CYCLE[slot % CYCLE.length]!
    while (!sizes[size]!.length) size = NEXT[size]!
    turned.push(sizes[size]!.shift()!)
    slot++
  }
  return { jumped, turned }
}

// The indexes of <blocks> in the list's order; <turn>: the list's slot of the six, <now> for the 3-day jump
export function order(blocks: string[][], turn = 0, now = new Date()): number[] {
  const pins = blocks.map(pin)
  const anchor = new Map<number, number | null>()      // an item Pinned after another: that one's index, when it is here
  pins.forEach(([kind, title], i) => {
    if (kind !== 'after') return
    const j = blocks.findIndex((b, k) => k !== i && bold(b).replace(/\.+$/, '').startsWith(plain(title!)))
    anchor.set(i, j < 0 ? null : j)
  })
  const follows = [...anchor].filter(([, j]) => j !== null).map(([i]) => i)
  const first = pins.map(([kind], i) => (kind === 'first' ? i : -1)).filter((i) => i >= 0)
  const rest = blocks.map((_, i) => i).filter((i) => !first.includes(i) && !follows.includes(i))
  const free = plainIdx(blocks)
  const { jumped, turned } = laid(blocks, free, turn, now)
  const ranked = [...jumped, ...turned]
  const out = [...first, ...rest.map((i) => (free.includes(i) ? ranked.shift()! : i))]
  let waiting = [...follows]
  while (waiting.length) {                              // each right after its item (and the ones put there before it)
    const placed = waiting.filter((i) => out.includes(anchor.get(i)!))
    if (!placed.length) { out.push(...waiting); break }       // pinned after one another in a ring: where they are
    for (const i of placed) {
      let at = out.indexOf(anchor.get(i)!) + 1
      while (at < out.length && anchor.get(out[at]!) === anchor.get(i)) at++
      out.splice(at, 0, i)
      waiting = waiting.filter((w) => w !== i)
    }
  }
  return out
}
