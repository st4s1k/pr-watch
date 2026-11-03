// The flow watch's signals, from PR Watch's move log (state-machine.log) and its tables (`pr-watch-ctl.sh states
// --json`): the maintainer, 2026-10-21: "a monitoring of some sort, to catch bugs in flow in time". Four signals, from
// table data only, no rule per case: (1) a move logged "would refuse" or "refused" (the tables have no row for it),
// (2) a key in one state past that state's time limit, (3) an expected next step that did not come in its time, (4) a
// kept PR or ticket step that GitHub or Jira contradicts (flowtruth.ts). A signal is open until its key moves on. The
// Mac's sleep never counts as time in a state (reader/sleep.ts). Pure, no $: flowlook.ts reads the world and tells the
// dev session.
import { hm, iso, isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { awake, hoursMinutes } from '../../devboard/hooks/reader/hang.ts'
import type { Note } from '../../devboard/hooks/reader/sleep.ts'

// What `pr-watch-ctl.sh states --json` prints (the contract, dev/specs/watchdog.md); limits, expects and truth may be left out
export type Table = {
  name: string
  owners: Record<string, string[]>                  // state: [words, kind]
  labels: Record<string, string>                    // state: the words for it
  limits: Record<string, number>                    // state: minutes it may stay
  expects: Record<string, [string, string, number][]>   // state: [[table, state, minutes], ...] that must follow; a
                                                    // table's state may be several split by |, any of them counts
  truth: Record<string, string[]>                   // state: the facts of GitHub or Jira it allows; a state not in it is not checked
}
export type States = { log: string; tables: Table[] }

// One log line: "<time> [would refuse |refused ]<table> <key>: <from> → <to> by <who> v<n>[ · <why>]"
export type Move = {
  at: Date; table: string; key: string; from: string; to: string; by: string; v: number
  refused: 'would' | 'refused' | ''; why: string
}

export type Kind = 'refused' | 'late' | 'missed' | 'truth'
export type Signal = { id: string; kind: Kind; key: string; table: string; state: string; since: string; line: string }
export type Saved = Signal & { first: string; said: boolean }

const MOVE = /^(\S+) (would refuse |refused )?(\S+) (\S+): (.+?) → (.+?) by (\S+) v(\d+)(?: · (.*))?$/
const WAITS = /(^| · )waits for \S/                 // a merge's why when the ticket's other PR is still open
const DAY = 24 * 60                                 // minutes: refusals and expected steps are looked at for a day

// The move on a log line; null for a flag line ("<word> in <state>") or anything else
export function moveOf(line: string): Move | null {
  const m = MOVE.exec(line.trim())
  const at = m && iso(m[1])
  if (!m || !at) return null
  const refused = m[2] ? (m[2].startsWith('would') ? 'would' : 'refused') : ''
  return { at, table: m[3]!, key: m[4]!, from: m[5]!, to: m[6]!, by: m[7]!, v: +m[8]!, refused, why: m[9] ?? '' }
}

export const movesIn = (lines: string[]) => lines.map(moveOf).filter((m): m is Move => !!m)

const only = <T>(x: unknown, ok: (v: unknown) => boolean) =>   // an object's entries that pass <ok>; none for anything else
  Object.fromEntries(Object.entries(x && typeof x === 'object' ? x : {}).filter(([, v]) => ok(v))) as Record<string, T>
const triple = (v: unknown) => Array.isArray(v) && typeof v[0] === 'string' && typeof v[1] === 'string' && typeof v[2] === 'number'

// The tables the states command printed; null when its output is no JSON with a list of tables (no such command yet).
// A field of the wrong kind is left out: the app's output never stops the watchdog.
export function tablesOf(stdout: string | null): States | null {
  try {
    const got = JSON.parse(stdout ?? '')
    if (!Array.isArray(got?.tables)) return null
    const tables: Table[] = got.tables.filter((t: unknown) => t && typeof t === 'object').map((t: Partial<Table>) => ({
      name: String(t.name ?? ''),
      owners: only(t.owners, (v) => Array.isArray(v)),
      labels: only(t.labels, (v) => typeof v === 'string'),
      limits: only(t.limits, (v) => typeof v === 'number'),
      expects: Object.fromEntries(Object.entries(only<unknown[]>(t.expects, (v) => Array.isArray(v)))
        .map(([k, v]) => [k, v.filter(triple)])),
      truth: Object.fromEntries(Object.entries(only<unknown[]>(t.truth, (v) => Array.isArray(v)))
        .map(([k, v]) => [k, v.filter((f) => typeof f === 'string')])),
    }))
    return { log: typeof got.log === 'string' ? got.log : '', tables }
  } catch {
    return null
  }
}

const old = (m: Move, now: Date) => (now.getTime() - m.at.getTime()) / 60000 > DAY   // past the day signals look back
const kept = (m: Move) => m.refused !== 'refused'   // a refused move did not happen; a "would refuse" one did

// The keys a move's why names: its words that are a key somewhere in the log
const named = (why: string, keys: Set<string>) => why.split(/[\s,;()]+/).filter((w) => keys.has(w))

// Signals 1: a move with no row, its key not moved on since
function refusals(moves: Move[], now: Date) {
  return moves.flatMap((m, i): Signal[] => {
    if (!m.refused || old(m, now) || moves.slice(i + 1).some((n) => kept(n) && n.table === m.table && n.key === m.key)) return []
    const since = isoSeconds(m.at)
    return [{ id: `refused ${m.table} ${m.key} ${since}`, kind: 'refused', key: m.key, table: m.table, state: m.to, since,
      line: `Flow: ${m.key} ${m.from} → ${m.to} by ${m.by}${m.why ? `: ${m.why}` : ''} (${m.table})` }]
  })
}

const word = (t: Table | undefined, state: string) => t?.labels[state] ?? state

// Signal 2: a key's last state is past its limit (minutes awake)
function lates(moves: Move[], tables: Table[], now: Date, asleep: Note[]) {
  const last = new Map<string, Move>()
  for (const m of moves.filter(kept)) last.set(`${m.table}\n${m.key}`, m)
  return [...last.values()].flatMap((m): Signal[] => {
    const t = tables.find((x) => x.name === m.table)
    const limit = t?.limits[m.to]
    const minutes = awake(m.at, now, asleep)
    if (limit === undefined || minutes <= limit || old(m, now)) return []
    const since = isoSeconds(m.at)
    const owner = t!.owners[m.to]?.[0]
    return [{ id: `late ${m.table} ${m.key} ${m.to} ${since}`, kind: 'late', key: m.key, table: m.table, state: m.to, since,
      line: `Flow: ${m.key} ${word(t, m.to)} ${hoursMinutes(minutes)} (limit ${limit})${owner ? `, owner ${owner}` : ''}` }]
  })
}

// The kept moves after the key's previous kept move (same table and key), <i> itself left out: a step logged just
// before a Merged line counts for it
function sincePrev(moves: Move[], i: number) {
  const m = moves[i]!
  let from = 0
  for (let j = i - 1; j >= 0; j--) {
    const n = moves[j]!
    if (kept(n) && n.table === m.table && n.key === m.key) { from = j + 1; break }
  }
  return moves.filter((n, j) => j >= from && j !== i && kept(n))
}

// Signal 3: a kept move (its key not moved on since) expects a later move (in another table, or its own) that did not come in its time. The one
// that came: of the same key, or of a key the first move's why names, or one whose why names the first move's key; in
// the move's time since its key's last move, and any of the expected state's several. A move whose why says "waits for
// <key>" expects nothing: the merge of a ticket's last open PR carries the expects. A state the ticket is already in
// (its step finishing or done, its Jira moved) from an earlier PR is not expected again.
function missed(moves: Move[], tables: Table[], now: Date, asleep: Note[]) {
  const keys = new Set(moves.map((m) => m.key))
  return moves.flatMap((m, i): Signal[] => {
    if (!kept(m) || old(m, now) || WAITS.test(m.why)) return []
    const t = tables.find((x) => x.name === m.table)
    const minutesAway = awake(m.at, now, asleep)
    const counts = sincePrev(moves, i)
    if (moves.slice(i + 1).some((n) => kept(n) && n.table === m.table && n.key === m.key)) return []   // its key moved on: nothing more is expected
    const names = named(m.why, keys)
    return (t?.expects[m.to] ?? []).flatMap(([table, state, minutes]): Signal[] => {
      const states = state.split('|')
      const came = counts.some((n) => n.table === table && states.includes(n.to) &&
        (n.key === m.key || names.includes(n.key) || named(n.why, keys).includes(m.key)))
      const was = moves.slice(0, i).filter((n) => kept(n) && n.table === table && (n.key === m.key || names.includes(n.key))).pop()
      const already = !!was && (states.includes(was.to) || (table === 'step' && was.to === 'done'))   // an earlier PR of the ticket did it
      if (came || already || minutesAway <= minutes) return []
      const shown = names.find((k) => moves.some((n) => n.table === table && n.key === k)) ?? m.key
      const since = isoSeconds(m.at)
      return [{ id: `missed ${m.table} ${m.key} ${m.to} ${table}:${state} ${since}`, kind: 'missed', key: m.key,
        table: m.table, state: m.to, since,
        line: `Flow: ${shown} ${m.table} ${word(t, m.to)} ${hm(m.at)}, no ${table} ` +
          `${word(tables.find((x) => x.name === table), states[0]!)} after ${minutes} min` }]
    })
  })
}

// The open signals, the log's moves oldest first; without tables only the first kind
export function signalsOf(moves: Move[], tables: Table[] | null, now: Date, asleep: Note[]): Signal[] {
  return [...refusals(moves, now), ...(tables ? [...lates(moves, tables, now, asleep), ...missed(moves, tables, now, asleep)] : [])]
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
export const FILE = 'flow.json'                     // in state/: the look's time, the day it said why, the open signals
export const NO_TABLES = "Flow: time limits from PR Watch's next release"
