// The ticket sessions that wait for the Mac (the maintainer, 2026-10-21: "ticket flow never waits on the dev
// pipeline; the dev runners yield"): PR Watch lists them (`prw mac-waits --json`), and while one is listed
// no runner starts an item, a session, a check or a release, and the tests job's suite stops. Said in queue.log once
// per wait: "holds: API-4817 waits for the Mac since 13:17", then "goes on: no ticket waits". A read that
// fails counts as no wait, its reason said once. Pure: the runner's world comes in as a MacWaitWorld, the real one in macworld.mjs.
// Rust has a copy for its release (board-window/src/ship/macwait.rs): change both or neither.
import { hm } from '../../devboard/hooks/reader/clock.ts'

export const POLL = 10                              // seconds between two looks while a ticket session waits
export const GOES_ON = 'goes on: no ticket waits'
export const failedLine = (why: string) => `mac-waits: ${why}: the runners go on as before`

// One session that waits: its process, since when (seconds since 1970), its folder and its ticket key (null: none)
export type MacWait = { pid: number; since: number; folder: string; key: string | null }
export type MacRead = MacWait[] | { failed: string }
export const waitsIn = (r: MacRead): MacWait[] => (Array.isArray(r) ? r : [])   // the sessions in a read; none when it failed

export type MacLook = {
  macWaits(): MacRead                               // the sessions that wait, or why the read failed
  say(line: string): void                           // a queue.log line
}
export type MacWaitWorld = MacLook & { sleep(seconds: number): void }

export type Hold = { said: string }                 // the hold's line said last ('': none is said now)

let told = ''                                       // the failed read said in this process (its reason)
export const forgetTold = () => { told = '' }

// The sessions in what `prw mac-waits --json` printed
export function waitsOf(json: any): MacRead {
  return Array.isArray(json?.waits) ? json.waits.filter((m: any) => m && typeof m === 'object') : { failed: 'prw mac-waits gave no waits list' }
}

const who = (m: MacWait) => m.key || m.folder?.split('/').filter(Boolean).pop() || 'a session'

// "API-4817 waits for the Mac"; several: the names joined, "wait"
export const whoWaits = (waits: MacWait[]) => `${waits.map(who).join(', ')} ${waits.length > 1 ? 'wait' : 'waits'} for the Mac`

// "<prefix>holds: API-4817 waits for the Mac since 13:17" (the oldest since)
export function holdLine(waits: MacWait[], prefix = '  '): string {
  const times = waits.map((m) => m.since).filter((t) => Number.isFinite(t)).map((t) => new Date(t * 1000))
  const since = times.sort((a, b) => a.getTime() - b.getTime())[0]
  return `${prefix}holds: ${whoWaits(waits)}` + (since ? ` since ${hm(since)}` : '')
}

// The sessions that wait now: none when none does, or when the read failed (its reason said once)
export function waiting(w: MacLook): MacWait[] {
  const r = w.macWaits()
  if (!Array.isArray(r)) {
    if (told !== r.failed) w.say('  ' + failedLine(r.failed))
    told = r.failed
    return []
  }
  told = ''
  return r
}

// True while anyone waits, its line said once (again when it changes); false once none does, "goes on" said once
// after a hold that was said
export function holds(w: MacLook, h: Hold, prefix = '  '): boolean {
  const list = waiting(w)
  if (list.length) {
    const line = holdLine(list, prefix)
    if (line !== h.said) w.say(line)
    h.said = line
    return true
  }
  if (h.said) {
    w.say(prefix + GOES_ON)
    h.said = ''
  }
  return false
}

// Returns once no ticket session waits; <stop> ends the wait early
export function holdWhile(w: MacWaitWorld, h: Hold = { said: '' }, stop: () => boolean = () => false) {
  while (holds(w, h) && !stop()) w.sleep(POLL)
}
