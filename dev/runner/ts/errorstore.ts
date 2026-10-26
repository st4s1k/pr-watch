// What became of PR Watch's error records the runner's triage took (state/errors.json), and how far each bug it queued
// got, read from the bug runner's lines in queue.log (the maintainer, 2026-10-06: "I wanna see errors acked in devboard
// and the status of their processing, and I want to be able to purge ... those that have been processed").
// tools/errorwatch.mjs writes it, under its lock; the dev board reads it (devboard/hooks/reader/errors.ts, whose
// follow() and status() this uses too: one following for both). An item dropped and queued again under a new title is
// followed under that title (devboard/hooks/reader/requeued.ts: the bug runner's inbox).
//
// Each entry: the record as taken (id, severity, source, message, detail, link, failingSince, and the PR Watch version
// it happened on: cameback.ts), when (taken), when it was given back (untaken: the triage did not finish), and what the
// triage decided (outcome: {kind, text, title, at}, for "back" also the fix that did not hold: {fix, fixedIn, commit};
// null until then), its lane (a runner's own error: tools) and when the dev chat was told
// (toldDev). A record that fails again is a new entry. Pure: the entries come in and are changed in place.
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { follow, status } from '../../devboard/hooks/reader/errors.ts'
import type { Requeue } from '../../devboard/hooks/reader/requeued.ts'
import { words } from './pyform.ts'
import { cut } from './queuefile.ts'

export type Entry = Record<string, unknown>
export type Rec = Record<string, unknown>
export const KINDS = ['bug', 'already', 'back', 'network', 'known', 'other']   // the triage's; "gone": PR Watch closed it first
export const QUEUED = ['bug', 'back']               // the kinds that queued an item, followed in queue.log
export const KEEP = 200                             // entries kept, the newest

const at = (now: Date) => isoSeconds(now)           // as Python's isoformat(timespec="seconds")

// The entries kept of a store's JSON: its records, none when it is no list
export const entriesOf = (found: unknown): Entry[] =>
  (Array.isArray(found) ? found.filter((e) => e && typeof e === 'object' && !Array.isArray(e)) : []) as Entry[]

// What a save keeps: the newest KEEP
export const kept = (entries: Entry[]) => entries.slice(-KEEP)

export const since = (r: Rec) => (r.failingSince || r.firstSeen) ?? null   // Python's: failingSince or firstSeen

// The records just taken: a new entry each, or the same failure taken again (given back before) made fresh
export function remember(entries: Entry[], records: Rec[], now: Date) {
  for (const r of records) {
    let e = entries.find((x) => x.id === r.id && (x.failingSince ?? null) === since(r))
    if (e === undefined) {
      e = { id: r.id }
      entries.push(e)
    }
    for (const k of ['severity', 'source', 'message', 'detail', 'link', 'version', 'lane']) e[k] = r[k] ?? null
    Object.assign(e, { failingSince: since(r), taken: at(now), untaken: null, outcome: null, toldDev: null })
  }
}

// The one line the dev chat hears about a record once the triage decided it: what failed, what became of it
export function devLine(e: Entry) {
  const o = (e.outcome ?? {}) as Record<string, unknown>
  const title = cut(words(String(o.title ?? o.text ?? '')), 60)
  const done = {
    bug: `Queued: ${e.lane === 'tools' ? 'tools bug' : 'bug'} "${title}".`,
    already: `Already queued: "${title}".`,
    back: `Came back: "${title}".`,
    network: 'Network drop, nothing queued.',
  }[String(o.kind)] ?? `Not queued: ${cut(words(String(o.text ?? o.kind ?? '')), 100)}.`
  return `Error: ${e.source}: ${cut(words(String(e.message ?? '')), 100)}. ${done}`
}

export const newest = (entries: Entry[], i: string) => entries.findLast((e) => e.id === i)

// The triage's word on record <i> (<more>: a "back"'s fix): false when no entry has that id
export function decide(entries: Entry[], i: string, kind: string, text: string, now: Date, more: Rec = {}) {
  const e = newest(entries, i)
  if (e === undefined) return false
  e.outcome = { kind, text, title: [...QUEUED, 'already'].includes(kind) ? text : null, at: at(now), ...more }
  e.untaken = null
  return true
}

// The ids taken and not settled: no outcome, not given back
export const pending = (entries: Entry[]) => entries.filter((e) => !e.outcome && !e.untaken).map((e) => e.id as string)

export function giveBack(entries: Entry[], ids: string[], now: Date) {
  for (const i of ids) {
    const e = newest(entries, i)
    if (e && !e.outcome) e.untaken = at(now)
  }
}

// Given back, then closed in PR Watch (recovered, or acknowledged by hand) before a triage took it again: it never
// comes again, so it is settled here. True when one was
export function gone(entries: Entry[], stillOpen: Set<unknown>, now: Date) {
  const found = entries.filter((e) => e.untaken && !e.outcome && !stillOpen.has(e.id))
  for (const e of found) e.outcome = { kind: 'gone', text: 'closed in PR Watch before the triage', title: null, at: at(now) }
  return found.length > 0
}

// Every entry with its status, whether it is finished and the title it is queued under now (queuedAs, only when
// dropped and queued again), newest first: errorwatch --list and --clear
export function listing(entries: Entry[], log: string[], requeued: Requeue[] = []) {
  const followed = follow(entries, log, requeued)
  const rows = entries.map((e): Entry & { status: string; done: boolean } => {
    const [s, done, now] = status(e, followed)
    return { ...e, status: s, done, ...(now ? { queuedAs: now } : {}) }
  })
  const key = (r: Entry) => [String(r.taken || ''), String(r.failingSince || '')]
  return rows.map((r, n) => ({ r, n })).sort((a, b) => {
    const [ka, kb] = [key(a.r), key(b.r)]
    const by = ka[0]! !== kb[0]! ? (ka[0]! < kb[0]! ? 1 : -1) : ka[1]! !== kb[1]! ? (ka[1]! < kb[1]! ? 1 : -1) : 0
    return by || a.n - b.n
  }).map(({ r }) => r)
}

const taken = (e: Entry) => JSON.stringify([e.id, e.taken ?? null])

// The finished entries out of the store (record <i>'s only, with <i>); how many
export function clear(entries: Entry[], log: string[], i: string | null = null, requeued: Requeue[] = []) {
  const drop = new Set(listing(entries, log, requeued).filter((r) => r.done && (i === null || r.id === i)).map(taken))
  entries.splice(0, entries.length, ...entries.filter((e) => !drop.has(taken(e))))
  return drop.size
}

// Records <ids>' decided entries out of the store, on the board's word that they are finished; how many
export function clearShown(entries: Entry[], ids: string[]) {
  const before = entries.length
  entries.splice(0, entries.length, ...entries.filter((e) => !(ids.includes(e.id as string) && e.outcome)))
  return before - entries.length
}
