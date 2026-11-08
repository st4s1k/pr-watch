// The flow watch's signals, from PR Watch's moves and tables, read through prw (`prw state moves --since <day> --json`,
// `prw tables --json`): the maintainer, 2026-10-21: "a monitoring of some sort, to catch bugs in flow in time". Two
// signals, from table data only, no rule per case: (1) a move that was refused (the tables have no row for it), (2) a
// key in one state past that state's time limit. A signal is open until its key moves on. The Mac's sleep never counts
// as time in a state (reader/sleep.ts). Pure, no $: flowlook.ts reads the world and tells the dev session.
import { iso, isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { awake, hoursMinutes } from '../../devboard/hooks/reader/hang.ts'
import type { Note } from '../../devboard/hooks/reader/sleep.ts'

// A table of `prw tables --json`, per state: its words, its owner and the minutes it may stay (left out: no limit)
export type Table = {
  name: string
  labels: Record<string, string>
  owners: Record<string, string>
  limits: Record<string, number>
}

// One move of `prw state moves --json`
export type Move = {
  at: Date; table: string; key: string; from: string; to: string; by: string; v: number
  refused: boolean; why: string
}

export type Kind = 'refused' | 'late'
export type Signal = { id: string; kind: Kind; key: string; table: string; state: string; since: string; line: string }
export type Saved = Signal & { first: string; said: boolean }

const DAY = 24 * 60                                 // minutes: refusals are looked at for a day

const str = (v: unknown) => (typeof v === 'string' ? v : '')

// The tables in what `prw tables --json` printed; null when it has no list of tables. A field of the wrong kind is
// left out: prw's output never stops the watchdog.
export function tablesOf(json: any): Table[] | null {
  if (!Array.isArray(json?.tables)) return null
  return json.tables.filter((t: unknown) => t && typeof t === 'object').map((t: any): Table => {
    const table: Table = { name: str(t.name), labels: {}, owners: {}, limits: {} }
    for (const s of Array.isArray(t.states) ? t.states : []) {
      if (!s || typeof s.id !== 'string') continue
      if (typeof s.word === 'string') table.labels[s.id] = s.word
      if (typeof s.owner === 'string') table.owners[s.id] = s.owner
      if (typeof s.limit === 'number') table.limits[s.id] = s.limit
    }
    return table
  })
}

// The moves in what `prw state moves --json` printed, oldest first as prw gives them; null when it has no list of moves
export function movesOf(json: any): Move[] | null {
  if (!Array.isArray(json?.moves)) return null
  return json.moves.flatMap((m: any): Move[] => {
    const at = m && iso(str(m.at))
    return at ? [{ at, table: str(m.tbl), key: str(m.key), from: str(m.from), to: str(m.to), by: str(m.by),
      v: Number(m.version) || 0, refused: m.refused === true, why: str(m.why) }] : []
  })
}

const old = (m: Move, now: Date) => (now.getTime() - m.at.getTime()) / 60000 > DAY   // past the day signals look back
const kept = (m: Move) => !m.refused               // a refused move did not happen

// Signal 1: a refused move, its key not moved on since
function refusals(moves: Move[], now: Date) {
  return moves.flatMap((m, i): Signal[] => {
    if (!m.refused || old(m, now) || moves.slice(i + 1).some((n) => kept(n) && n.table === m.table && n.key === m.key)) return []
    const since = isoSeconds(m.at)
    return [{ id: `refused ${m.table} ${m.key} ${since}`, kind: 'refused', key: m.key, table: m.table, state: m.to, since,
      line: `Flow: ${m.key} ${m.from} → ${m.to} by ${m.by}${m.why ? `: ${m.why}` : ''} (${m.table})` }]
  })
}

const word = (t: Table | undefined, state: string) => t?.labels[state] ?? state

// Signal 2: a key's last state is past its limit (minutes awake). A PR In review whose review pass is coming (its last
// pass move leads to queued, running or paused) is not late: it waits on the pass, which has its own limits. While
// checks are Manual no PR state is late: nothing moves a PR until Check now is pressed (the maintainer, 2026-11-08), and
// when Manual ends the whole time in the state counts.
function lates(moves: Move[], tables: Table[], now: Date, asleep: Note[], manual: boolean) {
  const last = new Map<string, Move>()
  for (const m of moves.filter(kept)) last.set(`${m.table}\n${m.key}`, m)
  const coming = (m: Move) => m.table === 'pr' && m.to === 'in_review' &&
    ['queued', 'running', 'paused'].includes(last.get(`pass\n${m.key}`)?.to ?? '')
  return [...last.values()].flatMap((m): Signal[] => {
    if (coming(m) || (manual && m.table === 'pr')) return []
    const t = tables.find((x) => x.name === m.table)
    const limit = t?.limits[m.to]
    const minutes = awake(m.at, now, asleep)
    if (limit === undefined || minutes <= limit || old(m, now)) return []
    const since = isoSeconds(m.at)
    const owner = t!.owners[m.to]
    return [{ id: `late ${m.table} ${m.key} ${m.to} ${since}`, kind: 'late', key: m.key, table: m.table, state: m.to, since,
      line: `Flow: ${m.key} ${word(t, m.to)} ${hoursMinutes(minutes)} (limit ${limit})${owner ? `, owner ${owner}` : ''}` }]
  })
}

// The open signals, the moves oldest first
export function signalsOf(moves: Move[], tables: Table[], now: Date, asleep: Note[], manual = false): Signal[] {
  return [...refusals(moves, now), ...lates(moves, tables, now, asleep, manual)]
}

// The saved list with the signals open now: each keeps its first time and whether it was said; a closed one is gone
export function merged(old: Saved[], open: Signal[], at: string): Saved[] {
  return open.map((s) => {
    const was = old.find((o) => o.id === s.id)
    return { ...s, first: was?.first ?? at, said: was?.said ?? false }
  })
}

export const DEV = 'pr-watch-dev'                    // the dev session's name (the flow watch finds the chat by the clone's folder instead,
// flowworld.mjs socketOf: the dev chat takes a topic's name now)
export const EVERY = 600                            // seconds between two looks
export const FILE = 'flow.json'                     // in state/: the look's time, why its last read failed, the open signals
