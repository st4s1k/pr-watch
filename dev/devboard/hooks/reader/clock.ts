// Times as the runners write them and as the board says them: a queue.log line's stamp ("2026-10-07 14:41 ..."),
// ISO times, pr-watch's rule for a time (14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41), and the few sums the
// reader makes of minutes. Every time is this Mac's own.

const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sept', 'Oct', 'Nov', 'Dec']
const STAMP = /^(\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d)/

const pad = (n: number) => String(n).padStart(2, '0')

// A local time in the hour the clock goes back happens twice: take the later one, unless it is still ahead of <now>
// (a start at 03:24 read at 03:26 winter time ran 2 min, not 1 h 2 min)
export function local(y: number, mo: number, d: number, h: number, mi: number, s = 0, ms = 0, now = new Date()) {
  const first = new Date(y, mo, d, h, mi, s, ms)
  const later = new Date(first.getTime() + 3600000)
  const same = later.getHours() === h && later.getMinutes() === mi && later.getDate() === d
  return same && later.getTime() <= now.getTime() ? later : first
}

// A queue.log line's time, or null for a line without one
export function stamp(line: string, now = new Date()): Date | null {
  const m = STAMP.exec(line)
  return m ? local(+m[1]!, +m[2]! - 1, +m[3]!, +m[4]!, +m[5]!, 0, 0, now) : null
}

// An ISO time ("2026-10-07T14:41", with seconds, a zone or Z) as this Mac's; null when it is none
export function iso(text: unknown): Date | null {
  const s = String(text ?? '').trim()
  const m = /^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.(\d+))?)?)?(Z|[+-]\d\d:?\d\d)?$/.exec(s)
  if (!m) return null
  if (m[8]) {
    const at = new Date(s.replace(' ', 'T'))
    return Number.isNaN(at.getTime()) ? null : at
  }
  const ms = m[7] ? Math.floor(Number('0.' + m[7]) * 1000) : 0
  return local(+m[1]!, +m[2]! - 1, +m[3]!, +(m[4] ?? 0), +(m[5] ?? 0), +(m[6] ?? 0), ms)
}

export const hm = (at: Date) => pad(at.getHours()) + ':' + pad(at.getMinutes())
export const dayHm = (at: Date) => DAYS[at.getDay()] + ' ' + hm(at)   // "Tue 09:00", as usage.ts says the gate's times
export const ymd = (at: Date) => at.getFullYear() + '-' + pad(at.getMonth() + 1) + '-' + pad(at.getDate())
// When something ends: "at 18:41" on <now>'s date, "Fri 6 Nov 18:41" on another
export const backAt = (at: Date, now = new Date()) => ymd(at) === ymd(now) ? 'at ' + hm(at)
  : DAYS[at.getDay()] + ' ' + at.getDate() + ' ' + MONTHS[at.getMonth()]!.slice(0, 3) + ' ' + hm(at)
export const ymdhm = (at: Date) => ymd(at) + ' ' + hm(at)
export const mdhm = (at: Date) => pad(at.getMonth() + 1) + '-' + pad(at.getDate()) + ' ' + hm(at)   // "10-24 15:30", a Done row's
export const isoMinutes = (at: Date) => ymd(at) + 'T' + hm(at)
export const isoSeconds = (at: Date) => isoMinutes(at) + ':' + pad(at.getSeconds())   // as the runner writes a time
export const fileStamp = (at: Date) => isoSeconds(at).replace(/[-:]/g, '').replace('T', '-')   // an answer file's: 20261007-120000
export const plusMinutes = (at: Date, minutes: number) => new Date(at.getTime() + minutes * 60000)
export const midnight = (at: Date) => new Date(at.getFullYear(), at.getMonth(), at.getDate())   // the day's start
export const secondsBetween = (a: Date, b: Date) => (b.getTime() - a.getTime()) / 1000

// Calendar days from a to b (not 24 h spans)
function daysBetween(a: Date, b: Date) {
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  return Math.round((day(b) - day(a)) / 86400000)
}

// pr-watch's rule: 14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41
export function when(at: Date, now: Date) {
  const days = daysBetween(at, now)
  if (days === 0) return hm(at)
  if (days === 1) return 'yesterday ' + hm(at)
  if (days < 7) return dayHm(at)
  return at.getDate() + ' ' + MONTHS[at.getMonth()] + ' ' + hm(at)
}

// ps's etime, [[dd-]hh:]mm:ss, in seconds
export function secs(etime: string) {
  const [days, rest] = etime.includes('-') ? etime.trim().split('-') : ['', etime.trim()]
  const parts = (rest || '').split(':').map(Number)
  while (parts.length < 3) parts.unshift(0)
  return (days ? Number(days) : 0) * 86400 + parts[0]! * 3600 + parts[1]! * 60 + parts[2]!
}

// Python's round: a half to the even one only when the number is that half exactly (2.5 → 2, 0.125 → 0.12); 2.675 is
// a little under its half as binary holds it, so 2.67. A half at <digits> places is exact only when its numerator
// divides by 5 ** digits; anything else, toFixed rounds the number as binary holds it
export function round(x: number, digits = 0) {
  const scale = 10 ** digits
  const n = Math.round(x * 2 * scale)
  if (x * 2 * scale === n && n % 2 !== 0 && n % 5 ** digits === 0) {
    const floor = (n - 1) / 2
    return (floor % 2 === 0 ? floor : floor + 1) / scale
  }
  return Number(x.toFixed(digits))
}

// The middle one, or the mean of the middle two
export function median(xs: number[]) {
  const s = [...xs].sort((a, b) => a - b)
  const mid = Math.floor(s.length / 2)
  return s.length % 2 ? s[mid]! : (s[mid - 1]! + s[mid]!) / 2
}
