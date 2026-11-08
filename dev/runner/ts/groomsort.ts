// The groom's list work, pure (the maintainer, 2026-10-07: "you can even groom the queue"): the place a new item gets
// (queue-add; the order is devboard/hooks/reader/order.ts, the one order of every list), the turn a started item moves
// on, and the groom record's summary. The tool groom (tools/groom.mjs) reads
// and writes the files.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { laneBy, RUNNERS, type LaneId } from '../../devboard/hooks/reader/lanetable.ts'
import { CYCLE, laid, order, plainIdx, queued } from '../../devboard/hooks/reader/order.ts'
import { titleOf } from './queuedir.ts'
import type { Block } from './queuefile.ts'

const state = (id: LaneId) => laneBy('id', id)!.state!      // a lane's name in queue-turns.json and the groom record (lanetable.ts)
export const LISTS = [state('app'), state('bugs'), state('refactor'), state('tools')]
export const SCOPES: Record<string, string[]> = { queues: [state('app'), state('bugs'), state('refactor')], tools: [state('tools')],
  all: LISTS }                                      // the lists one groom session looks at (all: the model sweep's, every lane)
export type Turns = { [key: string]: unknown }
export const EMPTY_TURNS = Object.fromEntries(RUNNERS.map((r) => [r.id, 0]))   // keyed by id (read by id or old name: keyed)
export type Note = { list: string; title: string; why: string; to?: 'later' | 'deleted' | 'left' | 'queued' | 'reworded' }   // to: where
                                                    // a dropped or moved item went, or 'reworded' (its words were rewritten)
export type GroomRecord = { at: string; dropped: Note[]; changed: Note[] }   // changed: moves and rewrites
export const EMPTY: GroomRecord = { at: '', dropped: [], changed: [] }

// (where a new item goes, 1 for the top; the list's items in order, without it): <items> the list's texts, <text> the
// new item's, <turn> the list's slot (the saved turns)
export function place(items: string[], text: string, turn = 0, now = new Date()): [number, string[]] {
  if (queued(text) === null) text += `\nQueued: ${ymdhm(now)}`   // new: the newest of its size and kind, as inbox-take
  const next = order([...items.map((i) => i.split('\n')), text.split('\n')], turn, now)   // stamps it
  return [next.indexOf(items.length) + 1, next.filter((i) => i < items.length).map((i) => items[i]!)]
}

// Whose turn it is in state/queue-turns.json: the tools' queue and the tests runner's (their folders) have their own, else
// the lane's. <name>: the folder's name
export const turnKey = (name: string, lane: string) => laneBy('folder', name)?.state ?? lane

// The list's turn moved on past <title>, an item a runner started: each item of its size before it took a slot too.
// null (no change) for a pinned, placed-last or 3-day item, or one not in the list
export function turnPast(blocks: Block[], at: number, title: string, now: Date): number | null {
  const want = title.replace(/\.+$/, '')
  const { turned } = laid(blocks, plainIdx(blocks), at, now)
  const k = turned.findIndex((i) => titleOf(blocks[i]!.join('\n')).replace(/\.+$/, '') === want)
  return k < 0 ? null : (at + k + 1) % CYCLE.length
}

// What a scope's groom session did, in one line for queue.log: the cuts and moves that went to later/, those moved to the
// queue, those deleted (one that left outright counts as deleted), those folded into another (their why starts "folded into"),
// those cut through an inbox, those reworded. The moved-to-queued, folded, cut and reworded parts show only above 0
export function summary(record: Partial<GroomRecord>, scope: string): string {
  const mine = (notes: Note[] | undefined) => (notes ?? []).filter((x) => SCOPES[scope]!.includes(x.list))
  const dropped = mine(record.dropped)
  const changed = mine(record.changed)
  const folded = dropped.filter((x) => x.why.startsWith('folded into'))
  const unfolded = dropped.filter((x) => !folded.includes(x))
  const later = [...unfolded, ...changed].filter((x) => x.to === 'later')
  const queued = changed.filter((x) => x.to === 'queued')
  const reworded = changed.filter((x) => x.to === 'reworded')
  const deleted = unfolded.filter((x) => x.to === 'deleted' || x.to === 'left')
  const cut = dropped.filter((x) => x.to === undefined)   // through an inbox: the runner parks it as cut
  const said = (xs: Note[]) => xs.map((x) => `${x.title} (${x.list}: ${x.why})`).join('; ')
  const part = (n: Note[], what: string) => `${n.length} ${what}` + (n.length ? `: ${said(n)}` : '')
  const more = (n: Note[], what: string) => (n.length ? [part(n, what)] : [])
  return [part(later, 'to later'), ...more(queued, 'to queued'), part(deleted, 'deleted'), ...more(folded, 'folded'),
    ...more(cut, 'cut'), ...more(reworded, 'reworded')].join(' · ')
}

// Whether a summary line says the session did something: any of its counts is above 0
export const acted = (line: string) => line.split(' · ').some((p) => /^[1-9]\d* /.test(p))
