// The ticket sessions that wait for the Mac (the maintainer, 2026-10-21: "ticket flow never waits on the dev
// pipeline; the dev runners yield"): PR Watch lists them (`pr-watch-ctl.sh mac-waits --json`), and while one is listed
// no runner starts an item, a session, a check or a release, and the tests job's suite stops. Said in queue.log once
// per wait: "holds: API-4817 waits for the Mac since 13:17", then "goes on: no ticket waits". A PR Watch without the
// word counts as no wait, said once. Pure: the runner's world comes in as a MacWaitWorld, the real one in macworld.mjs.
import { hm, iso } from '../../devboard/hooks/reader/clock.ts'

export const POLL = 10                              // seconds between two looks while a ticket session waits
export const GOES_ON = 'goes on: no ticket waits'
export const MISSING = 'mac-waits: PR Watch has no such word yet: the runners go on as before'

// One session that waits: its process, since when (UTC), its folder and its ticket key (null when it has none)
export type MacWait = { pid: number; since: string; folder?: string; key?: string | null }

export type MacLook = {
  macWaits(): MacWait[] | null                      // the sessions that wait; null when PR Watch has no such word
  say(line: string): void                           // a queue.log line
}
export type MacWaitWorld = MacLook & { sleep(seconds: number): void }

export type Hold = { said: string }                 // the hold's line said last ('': none is said now)

let told = false                                    // the missing word was said in this process
export const forgetTold = () => { told = false }

// The sessions in what the command printed; null when that is no JSON list (an older PR Watch prints its usage)
export function waitsOf(out: string | null): MacWait[] | null {
  if (out === null) return null
  try {
    const list = JSON.parse(out)
    return Array.isArray(list) ? list : null
  } catch {
    return null
  }
}

const who = (m: MacWait) => m.key || m.folder?.split('/').filter(Boolean).pop() || 'a session'

// "API-4817 waits for the Mac"; several: the names joined, "wait"
export const whoWaits = (waits: MacWait[]) => `${waits.map(who).join(', ')} ${waits.length > 1 ? 'wait' : 'waits'} for the Mac`

// "<prefix>holds: API-4817 waits for the Mac since 13:17" (the oldest since)
export function holdLine(waits: MacWait[], prefix = '  '): string {
  const since = waits.map((m) => iso(m.since)).filter((d): d is Date => !!d).sort((a, b) => a.getTime() - b.getTime())[0]
  return `${prefix}holds: ${whoWaits(waits)}` + (since ? ` since ${hm(since)}` : '')
}

// The sessions that wait now: none when none does, or when PR Watch has no such word (said once)
export function waiting(w: MacLook): MacWait[] {
  const list = w.macWaits()
  if (list === null) {
    if (!told) w.say('  ' + MISSING)
    told = true
    return []
  }
  return list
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
