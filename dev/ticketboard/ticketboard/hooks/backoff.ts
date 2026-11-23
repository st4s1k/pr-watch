// How long the board waits between reads. It never stops by itself (the maintainer, 2026-11-09: "ticketboard refresh
// should never stop, just backoff, and as soon as changes happen, reset refresh timer to the lowest interval again").
// Jira and GitHub are asked after 30 s, then 1, 2, 4, 8 min, then every 15 min for good; the WORK.md URL checks after
// 2 min, then 4, 8, then every 15 min. Each read that finds nothing changed lengthens the wait; a change found by any
// read, a press on the pane, opening it or Resume sets all three back to their lowest. Only the Pause button stops the
// reads, by hand. Pure, no $: state.ts keeps the numbers, the hooks only call these.
import type { Data } from './model.ts'

export const BASE_MS = 30 * 1000
export const URL_BASE_MS = 2 * 60 * 1000
export const MAX_MS = 15 * 60 * 1000

// The wait after a read: back to the base on a change, else twice as long, never past the top
export const nextWait = (wait: number, changed: boolean, base = BASE_MS): number => (changed ? base : Math.min(MAX_MS, Math.max(base, wait) * 2))

// What the board remembers of its pace: the wait for each reader
export type Pace = { github: number; jira: number; urls: number }
export const fresh = (): Pace => ({ github: BASE_MS, jira: BASE_MS, urls: URL_BASE_MS })

// A scheduled read of `who` ended. A change sets all three waits back to their lowest; else that reader's wait grows
export function observed(p: Pace, who: keyof Pace, changed: boolean): Pace {
  return changed ? fresh() : { ...p, [who]: nextWait(p[who], false, who === 'urls' ? URL_BASE_MS : BASE_MS) }
}

// How long gh's answers stay good for a read made between the scheduled ones (the local read every 10 s, the closed pane's):
// 30 s, and with a longer wait just under it, so that only the scheduled read asks GitHub
export const cacheSeconds = (wait: number): number => Math.max(30, Math.round(wait / 1000) - 2)

// A due time pulled in when the wait got shorter; never pushed out
export const sooner = (due: number, now: number, wait: number): number => Math.min(due, now + wait)

const two = (n: number) => String(n).padStart(2, '0')
export const hhmm = (ms: number): string => {
  const d = new Date(ms)
  return two(d.getHours()) + ':' + two(d.getMinutes())
}
export const pausedLine = (at: number): string => 'Paused by you at ' + hhmm(at)

// The pause, as kept in $.store for every session: whether, and since when. A record without `by: 'hand'` is an old
// auto-pause (0.42.0 to 0.44.0) and counts as not paused
export type Pause = { on: boolean; since: number }
export function parsePause(raw: unknown): Pause {
  const r = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {}
  return { on: r.on === true && r.by === 'hand', since: typeof r.since === 'number' ? r.since : 0 }
}

// What the board shows of a read, apart from the time it was made and the other sessions (those move on their own):
// two reads with the same signature found nothing changed
export function signature(data: Data | null): string {
  if (!data) return ''
  const { now: _now, sessions: _sessions, ...rest } = data as Record<string, unknown>
  return JSON.stringify(rest)
}
