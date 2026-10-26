// /progress's "Needs your answer" (specs/progress-format.txt): the groom's questions, then what is parked in PR
// Watch's WORK.md and in the tools' work.md and queue folder; each its question, then its proof.
import type { BoardData, Parked } from '../model.ts'
import { plain, short } from './text.ts'

export type Need = { ask: string; proof: string }

const NOUN: Record<string, string> = { queue: 'item', bugs: 'bug', waiting: 'parked item', tools: 'tools item' }

// A sentence: a first word of small letters made big, a full stop at the end unless it has one
function sentence(s: string) {
  const t = s.trim()
  if (!t) return ''
  return (/^[a-z]+\b/.test(t) ? t[0]!.toUpperCase() + t.slice(1) : t) + (/[.?!]$/.test(t) ? '' : '.')
}

// A list's parked items with their questions; their titles alone from a read that has no questions
const parked = (titles: string[], questions: Parked[] | undefined): Parked[] => questions ?? titles.map((title) => ({ title, question: '' }))

// The tools' parks kept as files (reader/lanepark.ts), each with its why as its question
// (a cut item is archived, not a question)
const folderParks = (d: BoardData): Parked[] => (d.parked?.tools ?? []).filter((r) => r.file && !r.why.startsWith('cut:')).map((r) => ({ title: r.title, question: r.why }))

// The groom's asks first; a parked item it asks about is said once, as its ask
export function needs(d: BoardData): Need[] {
  const asks = d.queue?.groom?.asks || []
  const groom = asks.map((a) => ({ ask: 'Drop ' + (NOUN[a.list] ?? a.list) + ' "' + short(a.title) + '"?', proof: sentence(a.why) }))
  const asked = (list: string) => (p: Parked) => !asks.some((a) => a.list === list && !!plain(a.title) && plain(p.title).startsWith(plain(a.title)))
  const said = (what: string, file: string) => (p: Parked) => ({ ask: what + ' "' + short(p.title) + '":',
    proof: sentence(p.question) || 'See ' + file + '.' })
  return [...groom, ...parked(d.queue?.parked || [], d.queue?.questions).filter((p) => !p.gone).filter(asked('waiting')).map(said('Parked', 'WORK.md')),
    ...parked(d.tools?.waiting || [], d.tools?.questions).filter(asked('tools')).map(said('Parked tools item', 'work.md')),
    ...folderParks(d).filter(asked('tools')).map(said('Parked tools item', 'dev/queue/parked/tools/'))]
}
