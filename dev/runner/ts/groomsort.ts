// The groom's list work, pure (the maintainer, 2026-10-07: "you can even groom the queue"): a list put in the order
// (devboard/hooks/reader/order.ts, the one order of every list) by the fewest moves, the place a new item gets
// (queue-add), the turn a started item moves on, the Queued: lines from git (runner/ts/tools/groom.mjs reads git), and
// the groom record's summary. The tool groom (tools/groom.mjs) reads and writes the files.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { bucket, CYCLE, laid, order, overdue, plainIdx, queued } from '../../devboard/hooks/reader/order.ts'
import { titleOf } from './queuedir.ts'
import { QUEUED, readable, type Block } from './queuefile.ts'

export const LISTS = ['queue', 'bugs', 'waiting', 'tools']
export const SCOPES: Record<string, string[]> = { queues: ['queue', 'bugs', 'waiting'], tools: ['tools'] }   // the lists
                                                    // one groom session looks at
export type Turns = { [key: string]: unknown; said?: string[] }
export const EMPTY_TURNS = { queue: 0, bugs: 0, testfix: 0, tools: 0, said: [] as string[] }
export type Note = { list: string; title: string; why: string; to?: 'later' | 'deleted' | 'left' }   // to: where a dropped item went
export type GroomRecord = { at: string; dropped: Note[]; asks: Note[] }
export const EMPTY: GroomRecord = { at: '', dropped: [], asks: [] }

// (where a new item goes, 1 for the top; the list's items in order, without it): <items> the list's texts, <text> the
// new item's, <turn> the list's slot (the saved turns)
export function place(items: string[], text: string, turn = 0, now = new Date()): [number, string[]] {
  if (queued(text) === null) text += `\nQueued: ${ymdhm(now)}`   // new: the newest of its size and kind, as inbox-apply
  const next = order([...items.map((i) => i.split('\n')), text.split('\n')], turn, now)   // stamps it
  return [next.indexOf(items.length) + 1, next.filter((i) => i < items.length).map((i) => items[i]!)]
}

export type Move = [string, number, number]          // an item's title, its place before and after (1 for the top)

// (the blocks in the list's order, the moves of those that moved): the fewest items that, taken out and put back, make
// the new order; the others keep theirs, relative to each other
export function groomed(items: Block[], turn = 0, now = new Date()): [Block[], Move[]] {
  const next = order(items, turn, now)
  const runs: number[][] = []                         // runs[k]: the longest kept order ending at next[k]
  for (const i of next) {
    let best: number[] | null = null                  // the first longest of the runs before that end below i
    for (const r of runs) if (r.at(-1)! < i && (!best || r.length > best.length)) best = r
    runs.push(best ? [...best, i] : [i])
  }
  let kept: number[] = []                             // of equal ones: the later items stay
  for (const r of runs) if (r.length >= kept.length) kept = r
  const name = (b: Block) => readable(b) || (b[0] ?? '').trim()   // one whose title never closes: its first line
  const moves: Move[] = []
  next.forEach((i, k) => {
    if (!kept.includes(i) && i !== k) moves.push([name(items[i]!), i + 1, k + 1])
  })
  return [next.map((i) => items[i]!), moves]
}

// Whose turn it is in state/queue-turns.json: the tools' queue (its folder, or its work.md) and the tests runner's (its
// folder, or its tests-work.md) have their own, else the lane's. <name>: the file's or the folder's name
export const turnKey = (name: string, lane: string) =>
  ({ 'work.md': 'tools', tools: 'tools', 'tests-work.md': 'testfix', tests: 'testfix' } as { [k: string]: string })[name] ?? lane

// The size that goes next in the ordered <blocks>: the first one the turns placed (a pinned, untagged or 3-day one is
// not); the slot's own when none
export function nextSize(blocks: Block[], at: number, now: Date): string {
  const free = plainIdx(blocks).find((i) => !overdue(blocks[i]!.join('\n'), now))
  return free === undefined ? CYCLE[at % CYCLE.length]! : bucket(blocks[free]!.join('\n'))
}

// The list's turn moved on past <title>, an item a runner started: each item of its size before it took a slot too.
// null (no change) for a pinned, placed-last or 3-day item, or one not in the list
export function turnPast(blocks: Block[], at: number, title: string, now: Date): number | null {
  const want = title.replace(/\.+$/, '')
  const { turned } = laid(blocks, plainIdx(blocks), at, now)
  const k = turned.findIndex((i) => titleOf(blocks[i]!.join('\n')).replace(/\.+$/, '') === want)
  return k < 0 ? null : (at + k + 1) % CYCLE.length
}

const FIRST = /^(?:\d+\.|[-*]) \*\*(.*?\S)(?:\*\*|$)/  // the title's part on the item's first line

// (<items> with a "Queued:" line from git on each that had none, the titles stamped): an item with no "Queued:" line
// gets one from git, the time its title first came into the file (the maintainer, 2026-10-21: "Items already queued
// get their stamp once, from git"). inbox-apply stamps only the items that come in; the ones already in WORK.md had
// none and never took the 3-day jump. The groom's sort does it at every apply, so a list is stamped once, in the
// runner's own queue commit; then only an item with no stamp costs a look. <firstSeen>(title): when the title, as it
// stands on the item's first line (a title that runs onto the next line: its first part) without its final ".",
// first came into the file, "YYYY-MM-DD HH:MM" local time; null when git has no such commit (no stamp, looked up
// again at the next sort). The line goes after the item's last line that is not blank
export function stamped(items: Block[], firstSeen: (title: string) => string | null): [Block[], string[]] {
  const out: Block[] = []
  const titles: string[] = []
  for (const block of items) {
    const title = (block[0] !== undefined ? FIRST.exec(block[0])?.[1] : undefined) ?? ''
    const at = title && !QUEUED.test(block.join('\n')) ? firstSeen(title.replace(/\.+$/, '')) : null
    if (!at) {
      out.push(block)
      continue
    }
    let end = block.length
    while (end > 0 && !block[end - 1]!.trim()) end--
    out.push([...block.slice(0, end), `   Queued: ${at}`, ...block.slice(end)])
    titles.push(readable(block) || title)
  }
  return [out, titles]
}

// What a scope's groom session did, in one line for queue.log: the cuts that went to later/, those deleted (one that left
// outright counts as deleted), those cut through an inbox, the questions asked
export function summary(record: Partial<GroomRecord>, scope: string): string {
  const mine = (notes: Note[] | undefined) => (notes ?? []).filter((x) => SCOPES[scope]!.includes(x.list))
  const dropped = mine(record.dropped)
  const later = dropped.filter((x) => x.to === 'later')
  const deleted = dropped.filter((x) => x.to === 'deleted' || x.to === 'left')
  const cut = dropped.filter((x) => x.to === undefined)   // through an inbox: the runner parks it as cut
  const asks = mine(record.asks)
  const said = (xs: Note[]) => xs.map((x) => `${x.title} (${x.list}: ${x.why})`).join('; ')
  const part = (n: Note[], what: string) => `${n.length} ${what}` + (n.length ? `: ${said(n)}` : '')
  return `${part(later, 'to later')} · ${part(deleted, 'deleted')}${cut.length ? ` · ${part(cut, 'cut')}` : ''} · ${part(asks, 'asked')}`
}
