// The one order of every list (the maintainer, 2026-10-07: "you can even groom the queue"): the board's list uses this
// file (queuefolder.ts). The groom's sort, the place queue-add gives a new item and the runner's pick use its Rust twin
// (board-window/src/reader/order.rs): a change goes in both.
// The order of a list's items: an item Pinned first at the top, in the order they came; one Pinned (right) after
// "<title>" right after that item (where it is, when that item is not in the list); another Pinned item, and one with
// no *(size · kind)* tag, where it is; one Placed last (or Pinned last) at the bottom, after every other item, in the
// order they came (the maintainer, 2026-10-22: "I'd rather you not pin stuff to the bottom of the queue (any queue) but
// just move it there, so that if it stays too long our priority algo saves it from starvation"); the rest by turns over
// size (the maintainer, 2026-10-21: "I want a weighted round robin on the queues, to avoid item starvation"): S S S M M
// L, round and round, from the lane's saved turn; a size with no item passes its turn to the next (S, M, L, S); XL takes
// L's turn, after the L's (the maintainer, 2026-10-31: "allow xl"). In a size: bug, parity, behaviour, feature, docs, polish, then the oldest Queued first, the move-outs last. An item
// whose "Queued: YYYY-MM-DD HH:MM" line is over 3 days old goes right after the pinned ones, oldest first, whatever its
// size (a Placed last one too). An item is its lines (`blocks[i]`); the answer is the indexes in the new order.
import { TAG } from './items.ts'
import { BOLD, plain } from './text.ts'

export const KINDS = ['bug', 'parity', 'behaviour', 'feature', 'docs', 'polish']
export const CYCLE = 'SSSMML'                                     // the turns over size
export const NEXT: Record<string, string> = { S: 'M', M: 'L', L: 'S' }   // a size with no item passes its turn on
export const JUMP = 72 * 3600 * 1000                              // ms: an item queued longer ago goes next
const PIN = /Pinned:\s*(\w*)/
// a pin after another item: the rest of its line after the opening quote. That item's title may hold quotes itself
// (2026-10-22: no pin could name ""Where it is" for a teammate's PR you review…"), and a note may follow the closing
// quote: anchorOf finds where the title ends
const AFTER = /Pinned:\s*(?:right\s+)?after\s+["“](.*)/i
const CLOSE = /["”]/g                                             // where a quoted title may end
const LAST = /^\s*(?:Placed|Pinned):\s*last\b/im   // a line of its own: an item that names the rule in its text is not
const QUEUED = /^\s*Queued:\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2})/m   // an item's "Queued: <local time>" line (queuefile.QUEUED)

type Rank = [boolean, number]

// (a move-out, kind) of an item's text, the order inside a size, smaller first; null with no tag. A kind the six do not
// name (any one word, 2026-11-04) goes after polish
export function rank(text: string): Rank | null {
  const m = TAG.exec(text)
  if (!m) return null
  const known = KINDS.indexOf(m[2]!)
  return [text.trimStart().replace(/^\d+\. /, '').startsWith('**Move-out:'), known < 0 ? KINDS.length : known]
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

export type Pin = ['first' | 'here' | 'last' | null, null] | ['after', string]

// How an item is pinned: first, after "<title>" (the rest of the pin's line after the opening quote), last (a line
// "Placed: last …", or "Pinned: last …"), anywhere else ('here'), or not
export function pin(block: string[]): Pin {
  const text = block.join('\n')
  const m = PIN.exec(text)
  if (!m) return LAST.test(text) ? ['last', null] : [null, null]
  const word = m[1]!.toLowerCase()
  if (word === 'first') return ['first', null]
  const after = AFTER.exec(text)
  if (after && after[1]!.match(CLOSE)) return ['after', after[1]!]
  return LAST.test(text) ? ['last', null] : ['here', null]
}

// An item's bold title, numbered, bulleted or neither
const bold = (block: string[]) => (block[0] ? new RegExp(BOLD).exec(block[0])?.[1] ?? '' : '')

// The item <named> names (the text after a pin's opening quote), other than <self>; null when none. Its title ends at
// one of the closing quotes: the longest start before one that an item's title begins with names it; of the items
// whose titles begin so, the one whose title is just that, else the first
export function anchorOf(blocks: string[][], self: number, named: string): number | null {
  const titles = blocks.map((b) => plain(bold(b)))
  let found: number | null = null
  let longest = 0
  for (const m of named.matchAll(CLOSE)) {
    const start = plain(named.slice(0, m.index))
    if (!start || start.length <= longest) continue
    const hits = titles.map((t, j) => (j !== self && t.startsWith(start) ? j : -1)).filter((j) => j >= 0)
    if (!hits.length) continue
    found = hits.find((j) => titles[j] === start) ?? hits[0]!
    longest = start.length
  }
  return found
}

// The indexes of the blocks the turns place: not pinned (nor placed last), and with a size and kind the rule knows
export const plainIdx = (blocks: string[][]) =>
  blocks.map((_, i) => i).filter((i) => pin(blocks[i]!)[0] === null && rank(blocks[i]!.join('\n')) !== null)

// The indexes of the blocks placed last that waited 3 days: they go next as a plain item does
const lastJumps = (blocks: string[][], now: Date) =>
  blocks.map((_, i) => i).filter((i) => pin(blocks[i]!)[0] === 'last' && overdue(blocks[i]!.join('\n'), now))

// The indexes of the blocks that take the 3-day jump, in list order (the groom's sort says each once)
export const jumps = (blocks: string[][], now: Date) =>
  [...plainIdx(blocks), ...lastJumps(blocks, now)].filter((i) => overdue(blocks[i]!.join('\n'), now)).sort((a, b) => a - b)

// Tuples compared one part at a time
function cmp(a: number[], b: number[]) {
  const k = a.findIndex((x, i) => x !== b[i])
  return k < 0 ? 0 : a[k]! - b[k]!
}

// (the first items, the others) of the indexes the turns place: the S docs ones (the maintainer, 2026-11-03: "small change,
// no tests, should be quick, those kind of items should be prioritized"), then the 3-day ones, each oldest first; the others by the turns
// from slot <turn>: each size's items in its order, the slot's size next, an empty size passing its turn on
export function laid(blocks: string[][], idx: number[], turn: number, now: Date) {
  const text = (i: number) => blocks[i]!.join('\n')
  const stamp = (i: number) => queued(text(i)) ?? -Infinity      // an item with no stamp is older than any with one
  const small = (i: number) => TAG.exec(text(i))![1] === 'S' && TAG.exec(text(i))![2] === 'docs'   // words only: first
  const jumped = idx.filter((i) => small(i) || overdue(text(i), now))
    .sort((a, b) => Number(small(b)) - Number(small(a)) || stamp(a) - stamp(b) || a - b)
  const key = (i: number) => { const [move, kind] = rank(text(i))!; return [Number(TAG.exec(text(i))![1] === 'XL'), Number(move), kind] }   // an XL after the L's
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
  pins.forEach(([kind, named], i) => {
    if (kind === 'after') anchor.set(i, anchorOf(blocks, i, named))
  })
  const follows = [...anchor].filter(([, j]) => j !== null).map(([i]) => i)
  const first = pins.map(([kind], i) => (kind === 'first' ? i : -1)).filter((i) => i >= 0)
  const jumpers = lastJumps(blocks, now)
  const last = pins.map(([kind], i) => (kind === 'last' && !jumpers.includes(i) ? i : -1)).filter((i) => i >= 0)
  const rest = blocks.map((_, i) => i).filter((i) => !first.includes(i) && !follows.includes(i) && !last.includes(i))
  const free = [...plainIdx(blocks), ...jumpers].sort((a, b) => a - b)
  const { jumped, turned } = laid(blocks, free, turn, now)
  const ranked = [...jumped, ...turned]
  const out = [...first, ...rest.map((i) => (free.includes(i) ? ranked.shift()! : i)), ...last]
  let waiting = [...follows]
  while (waiting.length) {                              // each right after its item (and the ones put there before it)
    const placed = waiting.filter((i) => out.includes(anchor.get(i)!))
    if (!placed.length) {                               // pinned after one another in a ring: where they are, above
      out.splice(last.length ? out.indexOf(last[0]!) : out.length, 0, ...waiting)   // the ones placed last
      break
    }
    for (const i of placed) {
      let at = out.indexOf(anchor.get(i)!) + 1
      while (at < out.length && anchor.get(out[at]!) === anchor.get(i)) at++
      out.splice(at, 0, i)
      waiting = waiting.filter((w) => w !== i)
    }
  }
  return out
}
