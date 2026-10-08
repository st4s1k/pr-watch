// How long a runner waits after the account's usage limit stopped a session: until one minute after the limit resets
// (the maintainer, 2026-10-08, when a build stopped at 20:26 on "resets 8:50pm" started again at 20:56: "30 min?").
// The reset comes from the limit's message: its clock time and zone ("resets 8:50pm (Europe/Chisinau)": the next 20:50
// there from now; no zone: the Mac's; "will reset at 3pm" too), or the time stamp of the older "usage limit
// reached|1759845600". No time in it, or one more than 5 h away: 30 min, as before. Pure: the time comes in.

export const LIMIT_WAIT = 1800                      // seconds when the message names no reset time
export const AFTER_RESET = 60                       // seconds after the reset before the session starts again
export const LONGEST = 5 * 3600                     // a reset further away than this: LIMIT_WAIT instead
const DAY = 24 * 3600 * 1000

// The wait in seconds, and what the runner says: "again at 20:51 (the limit resets 20:50)" or "again in 30 min"
export type LimitWait = { seconds: number; again: string }

export const NO_RESET: LimitWait = { seconds: LIMIT_WAIT, again: `again in ${LIMIT_WAIT / 60} min` }

// The clock in <zone> ('': the Mac's) at <at>, as if that clock were UTC (ms)
function wallOf(at: Date, zone: string): number {
  const parts = new Intl.DateTimeFormat('en-US', { timeZone: zone || undefined, hourCycle: 'h23', year: 'numeric',
    month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric' }).formatToParts(at)
  const n = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? 0)
  return Date.UTC(n('year'), n('month') - 1, n('day'), n('hour'), n('minute'), n('second'))
}

// The next <hour>:<minute> in <zone> after <now>
function nextAt(now: Date, hour: number, minute: number, zone: string): Date {
  const wall = wallOf(now, zone)
  const today = new Date(wall)
  let target = Date.UTC(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate(), hour, minute)
  if (target <= wall) target += DAY
  let at = target - Math.round((wall - now.getTime()) / 60000) * 60000   // the zone's offset now
  at += target - wallOf(new Date(at), zone)        // the clocks changed between now and then
  return new Date(at)
}

// When the limit resets, and the zone its message names ('' none), from the limit's line; null when it names no time
export function resetOf(line: string, now: Date): { at: Date; zone: string } | null {
  const stamp = /\|(\d{10})\b/.exec(line)
  if (stamp) return { at: new Date(Number(stamp[1]) * 1000), zone: '' }
  const m = /\bresets?\s+(?:at\s+)?(\d{1,2})(?::(\d{2}))?\s*(am|pm)?(?:\s*\(([^)]+)\))?/i.exec(line)
  if (!m || (!m[2] && !m[3])) return null           // "resets Oct 9": a day, no time
  const [hour, minute, half, zone = ''] = [Number(m[1]), Number(m[2] ?? 0), (m[3] ?? '').toLowerCase(), m[4]?.trim()]
  if (minute > 59 || (half ? hour < 1 || hour > 12 : hour > 23)) return null
  const h = half ? (hour % 12) + (half === 'pm' ? 12 : 0) : hour
  try {
    return { at: nextAt(now, h, minute, zone), zone }
  } catch {                                         // a zone Intl does not know
    return null
  }
}

// <at> as 20:51 in <zone> ('': the Mac's)
const hhmm = (at: Date, zone: string) => new Intl.DateTimeFormat('en-GB', { timeZone: zone || undefined,
  hourCycle: 'h23', hour: '2-digit', minute: '2-digit' }).format(at)

// The wait after the limit's line <line> ('' none) at <now>
export function limitWait(line: string, now: Date): LimitWait {
  const reset = resetOf(line, now)
  if (!reset) return NO_RESET
  const left = reset.at.getTime() - now.getTime()
  if (left <= 0 || left > LONGEST * 1000) return NO_RESET
  const again = new Date(reset.at.getTime() + AFTER_RESET * 1000)
  return { seconds: Math.ceil((again.getTime() - now.getTime()) / 1000),
    again: `again at ${hhmm(again, reset.zone)} (the limit resets ${hhmm(reset.at, reset.zone)})` }
}
