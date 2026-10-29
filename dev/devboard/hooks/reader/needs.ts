// /progress's "Needs your answer" (specs/progress-format.txt): the groom's questions, then what is parked in each
// lane's folder dev/queue/parked/<lane>/ (reader/lanepark.ts); each its question, then its proof.
import type { BoardData } from '../model.ts'
import type { ParkLane, ParkedRow } from './lanepark.ts'
import { laneBy } from './lanetable.ts'
import { plain, short } from './text.ts'

export type Need = { ask: string; proof: string }

const NOUN: Record<string, string> = { queue: 'item', bugs: 'bug', waiting: 'parked item', tools: 'tools item' }
const PARKED: Record<ParkLane, { noun: string; list: string }> = {   // each lane: its word and its groom list
  queue: { noun: 'item', list: 'waiting' }, bugs: { noun: 'bug', list: 'waiting' },
  testfix: { noun: 'test', list: 'waiting' }, tools: { noun: 'tools item', list: 'tools' },
  rust: { noun: 'Rust item', list: 'waiting' } }

// A sentence: a first word of small letters made big, a full stop at the end unless it has one
function sentence(s: string) {
  const t = s.trim()
  if (!t) return ''
  return (/^[a-z]+\b/.test(t) ? t[0]!.toUpperCase() + t.slice(1) : t) + (/[.?!]$/.test(t) ? '' : '.')
}

// A lane's parked files with their why (a cut item is archived, not a question)
const filesOf = (d: BoardData, lane: ParkLane): ParkedRow[] => (d.parked?.[lane] ?? []).filter((r) => r.file && !r.why.startsWith('cut:'))

// The groom's asks first; a parked item it asks about is said once, as its ask
export function needs(d: BoardData): Need[] {
  const asks = d.queue?.groom?.asks || []
  const groom = asks.map((a) => ({ ask: 'Drop ' + (NOUN[a.list] ?? a.list) + ' "' + short(a.title) + '"?', proof: sentence(a.why) }))
  const asked = (list: string) => (r: ParkedRow) => !asks.some((a) => a.list === list && !!plain(a.title) && plain(r.title).startsWith(plain(a.title)))
  const said = (lane: ParkLane) => (r: ParkedRow) => ({ ask: 'Parked ' + PARKED[lane].noun + ' "' + short(r.title) + '":',
    proof: sentence(r.why) || 'See dev/queue/parked/' + laneBy('state', lane)!.folder + '/.' })
  return [...groom, ...(Object.keys(PARKED) as ParkLane[]).flatMap((lane) => filesOf(d, lane).filter(asked(PARKED[lane].list)).map(said(lane)))]
}
