// The board's Errors card: each PR Watch error record the runner's triage took (run-queue.sh errors; the store is
// state/errors.json, runner/errorstore.py writes it), what it decided and how far that got, from the log lines the read
// already holds; and how many were handled today and are still in progress. The same following as errorstore.py's
// follow() and status(), which errorwatch.py --list and --clear use (a change to one goes to the other, until the
// runner is TypeScript).
import type { ErrorCounts, ErrorOutcome, ErrorRow } from '../model.ts'
import { iso, stamp, when, ymd } from './clock.ts'
import { asRecord, readJson, str, type Io } from './io.ts'
import { plain } from './text.ts'

type Entry = Record<string, unknown>
const QUEUED = ['bug', 'back']                       // the kinds that queued an item, followed in queue.log
const WEEK_MS = 7 * 24 * 3600 * 1000                 // "came back this week": the last 7 days
const key = (title: unknown) => plain(str(title).trim()).trim()
const outcomeOf = (e: Entry) => (e.outcome && typeof e.outcome === 'object' ? (e.outcome as Record<string, unknown>) : null)

// Each item a triage queued (a bug, or one that came back), where it is: queued, building, shipping, pushed, fixed in vX.Y.Z or parked; only the bug
// runner's lines after the record was taken count
function follow(entries: Entry[], log: string[]) {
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
  if (!want.size) return state
  let cur: string | null = null
  let shipping = new Set<string>()
  let unreleased = new Set<string>()
  const fixed = (ts: Iterable<string>, v: string) => { for (const t of ts) state.set(t, 'fixed in ' + v) }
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
  return state
}

// Where it is and whether it is finished (× may clear it)
function status(e: Entry, followed: Map<string, string>): [string, boolean] {
  const o = outcomeOf(e)
  if (!o) return [e.untaken ? 'again in the next batch' : 'being looked at', false]
  if (!QUEUED.includes(str(o.kind))) return ['done', true]
  const s = followed.get(key(o.title)) ?? 'queued'
  return [s, s.startsWith('fixed') || s === 'parked']
}

// A record's time (UTC, ...Z) as this Mac's, in pr-watch's words
const local = (at: unknown, now: Date) => {
  const t = iso(String(at ?? '').replace('Z', '+00:00'))
  return t ? when(t, now) : ''
}

// The rows newest first, and the counts
export async function errors(io: Io, path: string, log: string[]): Promise<[ErrorRow[], ErrorCounts]> {
  const found = await readJson(io, path)
  const entries = (Array.isArray(found) ? found : []).filter((e) => e && typeof e === 'object' && !Array.isArray(e)) as Entry[]
  const followed = follow(entries, log)
  const rows = entries.map((e) => {
    const [s, done] = status(e, followed)
    return { e, status: s, done }
  }).sort((a, b) => {
    const ka = [str(a.e.taken), str(a.e.failingSince)]
    const kb = [str(b.e.taken), str(b.e.failingSince)]
    return ka[0]! !== kb[0]! ? (ka[0]! < kb[0]! ? 1 : -1) : ka[1]! === kb[1]! ? 0 : ka[1]! < kb[1]! ? 1 : -1
  })
  const shown: ErrorRow[] = rows.map(({ e, status: s, done }) => ({ id: String(e.id ?? ''), time: local(e.failingSince || e.taken, io.now),
    severity: str(e.severity), source: str(e.source), message: str(e.message), link: (e.link as string | null | undefined) ?? null,
    outcome: outcomeOf(e) as ErrorOutcome | null, status: s, done }))
  const today = ymd(io.now)
  const decidedAt = (e: Entry) => str(asRecord(outcomeOf(e)).at)
  const week = (e: Entry) => io.now.getTime() - (iso(decidedAt(e))?.getTime() ?? 0) < WEEK_MS
  const counts = { handled_today: rows.filter((r) => decidedAt(r.e).startsWith(today)).length,
    in_progress: rows.filter((r) => !r.done).length, done: rows.filter((r) => r.done).length,
    came_back: rows.filter((r) => outcomeOf(r.e)?.kind === 'back' && week(r.e)).length }
  return [shown, counts]
}
