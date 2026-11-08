// How long the board waits between reads, and when it stops: Jira and GitHub are asked after 30 s; every read that finds
// nothing changed doubles the wait (30 s, 1 min, 2 min ... up to 15 min); any change, or a press, goes back to 30 s; two
// hours with no change pause the reads (the maintainer, 2026-11-08: "button plus circuitbreaker-like backoff then
// auto-pause, if nothing changes"). Pure, no $: state.ts keeps the numbers, the hooks only call these.
import type { Data } from './model.ts'

export const BASE_MS = 30 * 1000
export const MAX_MS = 15 * 60 * 1000
export const QUIET_MS = 2 * 60 * 60 * 1000

// The wait after a read: back to the base on a change, else twice as long, never past the top
export const nextWait = (wait: number, changed: boolean): number => (changed ? BASE_MS : Math.min(MAX_MS, Math.max(BASE_MS, wait) * 2))

// What the board remembers of its pace: the wait for each reader and the time of the last change
export type Pace = { github: number; jira: number; changedAt: number }
export const fresh = (now: number): Pace => ({ github: BASE_MS, jira: BASE_MS, changedAt: now })

// A scheduled read of `who` ended. A change goes back to the base for both and is noted at `now`
export function observed(p: Pace, who: 'github' | 'jira', changed: boolean, now: number): Pace {
  return changed ? fresh(now) : { ...p, [who]: nextWait(p[who], false) }
}
// A press: both waits go back to the base (it is no change, so the quiet time goes on)
export const pressed = (p: Pace): Pace => ({ ...p, github: BASE_MS, jira: BASE_MS })

// Nothing has changed for two hours
export const quiet = (now: number, changedAt: number): boolean => now - changedAt >= QUIET_MS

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
export const pausedLine = (since: number): string => 'Paused: nothing changed since ' + hhmm(since)

// The pause, as kept in $.store for every session: whether, and since when nothing changed
export type Pause = { on: boolean; since: number }
export function parsePause(raw: unknown): Pause {
  const r = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {}
  return { on: r.on === true, since: typeof r.since === 'number' ? r.since : 0 }
}

// What the board shows of a read, apart from the time it was made and the other sessions (those move on their own):
// two reads with the same signature found nothing changed
export function signature(data: Data | null): string {
  if (!data) return ''
  const { now: _now, sessions: _sessions, ...rest } = data as Record<string, unknown>
  return JSON.stringify(rest)
}
