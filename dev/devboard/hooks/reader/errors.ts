// The board's Errors card: each PR Watch error record the runner's triage took (run-queue.sh errors; the store is
// state/errors.json, runner/ts/errorstore.ts writes it), what it decided and how far that got, from the log lines the
// read already holds and, for an item dropped and queued again, the bug runner's inbox (reader/requeued.ts); and how
// many were handled today and are still in progress. Its follow() and status() are errorwatch's too (--list, --clear:
// runner/ts/errorstore.ts), one following for both.
import type { ErrorCounts, ErrorOutcome, ErrorRow } from '../model.ts'
import { iso, stamp, when, ymd } from './clock.ts'
import { asRecord, readJson, str, type Io } from './io.ts'
import { plain } from './text.ts'
import { landed } from './landed.ts'
import { requeues, type Requeue } from './requeued.ts'

type Entry = Record<string, unknown>
const QUEUED = ['bug', 'back']                       // the kinds that queued an item, followed in queue.log
const CHANGE = 'WORK.md: queued '                    // the bug runner's queue change: "dropped <title start>; <title>; …"
const WEEK_MS = 7 * 24 * 3600 * 1000                 // "came back this week": the last 7 days
const key = (title: unknown) => plain(str(title).trim()).trim()
const outcomeOf = (e: Entry) => (e.outcome && typeof e.outcome === 'object' ? (e.outcome as Record<string, unknown>) : null)
const matches = (name: string, t: string) => !!name && (name.startsWith(t) || t.startsWith(name))   // a title start or whole

// Each followed title's state, and the title a dropped one was queued again as
export type Followed = { state: Map<string, string>; moved: Map<string, string>; want: Map<string, number> }

// Each item a triage queued (a bug, or one that came back), where it is: queued, building, shipping, pushed, fixed in vX.Y.Z, parked
// or dropped; one dropped and queued again in the same change under a new title is followed under that title from then
// on; only the bug runner's lines after the record was taken count
export function follow(entries: Entry[], log: string[], requeued: Requeue[]): Followed {
  const want = new Map<string, number>()
  for (const e of entries) {
    const o = outcomeOf(e) || {}
    const taken = iso(e.taken)
    if (!taken) continue
    taken.setSeconds(0, 0)
    if (QUEUED.includes(str(o.kind)) && str(o.title)) {
      const k = key(o.title)
      want.set(k, Math.min(taken.getTime(), want.get(k) ?? taken.getTime()))
    }
  }
  const state = new Map([...want.keys()].map((t) => [t, 'queued']))
  const moved = new Map<string, string>()
  if (!want.size) return { state, moved, want }
  let cur: string | null = null
  let shipping = new Set<string>()
  let unreleased = new Set<string>()
  const fixed = (ts: Iterable<string>, v: string) => { for (const t of ts) state.set(t, 'fixed in ' + v) }
  // A queue change that dropped a followed title: the item queued with it in that change (its removal's file in the
  // bug runner's inbox, its title among what the change queued) is followed from then on; with none, it is dropped
  const drop = (text: string, at: number) => {
    const parts = text.slice(CHANGE.length).split('; ')
    const names = parts.filter((p) => p.startsWith('dropped ')).map((p) => key(p.slice(8)))
    const queued = parts.filter((p) => !p.startsWith('dropped ')).join('; ')
    for (const t of [...want.keys()]) {
      if (at < want.get(t)! || moved.has(t) || state.get(t)!.startsWith('fixed') || !names.some((n) => matches(n, t))) continue
      const again = requeued.filter((r) => matches(key(r.start), t) && text.includes('dropped ' + r.start))
        .flatMap((r) => r.titles).find((n) => queued.includes(n))
      if (again !== undefined && key(again) === t) continue          // queued again under the same title
      shipping.delete(t)
      unreleased.delete(t)
      if (again === undefined) {
        state.set(t, 'dropped')
        continue
      }
      const n = key(again)
      moved.set(t, again)
      if (!state.has(n)) state.set(n, 'queued')
      want.set(n, Math.min(at, want.get(n) ?? at))
    }
  }
  for (const l of log) {
    const at = stamp(l)?.getTime()
    if (at === undefined) continue
    let text = l.slice(17)
    const bugs = text.startsWith('[bugs] ')
    const released = /^\s+released (v\S+)/.exec(bugs ? text.slice(7) : text)
    if (!bugs) {
      if (released) {                                // a release of main holds what the bug runner pushed before
        fixed(unreleased, released[1]!)
        unreleased = new Set()
      }
      continue
    }
    text = text.slice(7)
    const s = cur !== null ? state.get(cur) : undefined
    if (text.startsWith('start: ')) {
      cur = key(text.slice(7).split(' (while')[0])
      const now = state.get(cur)
      if (now !== undefined && at >= want.get(cur)! && now !== 'parked' && !now.startsWith('fixed')) state.set(cur, 'building')
    } else if (text.includes('  build session: READY ') && cur !== null && s === 'building') {
      state.set(cur, 'shipping')
      shipping.add(cur)
    } else if (/^(stopping|no progress on)/.test(text) && cur !== null && s === 'building') {
      state.set(cur, 'queued')                       // it is built again from the list
    } else if (released) {
      fixed([...shipping, ...unreleased], released[1]!)
      shipping = new Set()
      unreleased = new Set()
    } else if (/^\s+(nothing to release|release v\S+ failed)/.test(text)) {
      for (const t of shipping) state.set(t, 'pushed')
      for (const t of shipping) unreleased.add(t)
      shipping = new Set()
    } else if (text.startsWith(CHANGE)) {
      drop(text, at)
    } else {
      const parked = /^\s+parked "(.+?)":/.exec(text)
      const name = parked ? key(parked[1]) : ''
      for (const t of want.keys()) {
        if (name && (name.startsWith(t) || t.startsWith(name)) && at >= want.get(t)!) {
          state.set(t, 'parked')
          shipping.delete(t)
        }
      }
    }
  }
  return { state, moved, want }
}

// The error records each followed title came from: its own entries', and those of the titles it was queued again for
function recordsOf(entries: Entry[], moved: Map<string, string>): Map<string, string[]> {
  const ids = new Map<string, string[]>()
  for (const e of entries) {
    const o = outcomeOf(e)
    if (!o || !QUEUED.includes(str(o.kind)) || !str(o.title) || !str(e.id)) continue
    const seen = new Set<string>()                   // a loop ends where it began
    for (let t = key(o.title); !seen.has(t); t = key(moved.get(t) ?? t)) {
      seen.add(t)
      ids.set(t, [...(ids.get(t) ?? []), str(e.id)])
    }
  }
  return ids
}

// Where it is, whether it is finished (× may clear it) and the title its item is queued under now, when it was dropped
// and queued again under a new one ('' when not)
export function status(e: Entry, followed: Followed): [string, boolean, string] {
  const o = outcomeOf(e)
  if (!o) return [e.untaken ? 'again in the next batch' : 'being looked at', false, '']
  if (!QUEUED.includes(str(o.kind))) return ['done', true, '']
  let t = key(o.title)
  let title = ''
  const seen = new Set<string>()                     // dropped twice: the last title; a loop ends where it began
  while (followed.moved.has(t) && !seen.has(t)) {
    seen.add(t)
    title = followed.moved.get(t)!
    t = key(title)
  }
  const s = followed.state.get(t) ?? 'queued'
  return [s, s.startsWith('fixed') || s === 'parked' || s === 'dropped', title]
}

// A record's time (UTC, ...Z) as this Mac's, in pr-watch's words
const local = (at: unknown, now: Date) => {
  const t = iso(String(at ?? '').replace('Z', '+00:00'))
  return t ? when(t, now) : ''
}

// The rows newest first, and the counts; <inbox> the bug runner's (inbox/bugs)
export async function errors(io: Io, path: string, log: string[], inbox: string): Promise<[ErrorRow[], ErrorCounts]> {
  const found = await readJson(io, path)
  const entries = (Array.isArray(found) ? found : []).filter((e) => e && typeof e === 'object' && !Array.isArray(e)) as Entry[]
  const followed = follow(entries, log, entries.some((e) => QUEUED.includes(str(outcomeOf(e)?.kind))) ? await requeues(io, inbox) : [])
  // an item that landed or was dropped outside the bug runner (by hand, from the cloud): main's own commits say so
  const ids = recordsOf(entries, followed.moved)
  const open = new Map([...followed.want].filter(([t]) => ['queued', 'building'].includes(followed.state.get(t) ?? ''))
    .map(([t, taken]) => [t, { taken, ids: ids.get(t) ?? [], queued: followed.state.get(t) === 'queued' }]))
  for (const [t, end] of await landed(io, open)) followed.state.set(t, end)
  const rows = entries.map((e) => {
    const [s, finished, now] = status(e, followed)
    return { e, status: s, done: finished, now }
  }).sort((a, b) => {
    const ka = [str(a.e.taken), str(a.e.failingSince)]
    const kb = [str(b.e.taken), str(b.e.failingSince)]
    return ka[0]! !== kb[0]! ? (ka[0]! < kb[0]! ? 1 : -1) : ka[1]! === kb[1]! ? 0 : ka[1]! < kb[1]! ? 1 : -1
  })
  const shown: ErrorRow[] = rows.map(({ e, status: s, done, now }) => ({ id: String(e.id ?? ''), time: local(e.failingSince, io.now) || local(e.taken, io.now),
    severity: str(e.severity), source: str(e.source), message: str(e.message), link: (e.link as string | null | undefined) ?? null,
    lane: str(e.lane) || undefined, outcome: outcomeOf(e) as ErrorOutcome | null, status: s, done, ...(now ? { queuedAs: now } : {}) }))
  const today = ymd(io.now)
  const decidedAt = (e: Entry) => str(asRecord(outcomeOf(e)).at)
  const week = (e: Entry) => io.now.getTime() - (iso(decidedAt(e))?.getTime() ?? 0) < WEEK_MS
  const counts = { handled_today: rows.filter((r) => decidedAt(r.e).startsWith(today)).length,
    in_progress: rows.filter((r) => !r.done).length, done: rows.filter((r) => r.done).length,
    came_back: rows.filter((r) => outcomeOf(r.e)?.kind === 'back' && week(r.e)).length }
  return [shown, counts]
}
