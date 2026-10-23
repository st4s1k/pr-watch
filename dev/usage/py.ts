// Python's own ways with numbers and times, as usage/*.py had them, so the TypeScript port says the same to the digit
// (the gate's words, the board's numbers, the files in state/): round() and the f-string formats (a half to the even
// one), max() and min() (NaN and -0 as Python has them), float() of gate.json's and the arguments' words, truthiness,
// and datetime: a moment in whole microseconds since 1970 (timedelta rounds a float of seconds to the microsecond),
// its isoformat, and this Mac's time as strftime says it. Pure.
import { round } from '../devboard/hooks/reader/clock.ts'

export { round }

export const SECOND = 1e6                            // a moment and a span are microseconds
export const MINUTE = 60 * SECOND
export const HOUR = 60 * MINUTE
export const DAY = 24 * HOUR

const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
const pad = (n: number, w = 2) => String(n).padStart(w, '0')

// max(a, b) and min(a, b): the first unless the second is larger (smaller); NaN never wins
export const pyMax = (a: number, b: number) => (b > a ? b : a)
export const pyMin = (a: number, b: number) => (b < a ? b : a)

// Whether Python reads it as true: 0, '', null, an empty list or dict are false
export function truthy(v: unknown): boolean {
  if (Array.isArray(v)) return v.length > 0
  if (v && typeof v === 'object') return Object.keys(v).length > 0
  return typeof v === 'number' ? v !== 0 : !!v
}

// A dict, as Python's isinstance(v, dict) says
export const isDict = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)

// The errors usage.py caught by name: a key not there, a value it could not read, a file it could not open (node's,
// with a code), and JSON it could not read (SyntaxError: Python's ValueError)
export class KeyError extends Error {}
export class ValueError extends Error {}
export const isOSError = (e: unknown) => e instanceof Error && typeof (e as { code?: unknown }).code === 'string'
export const isValueError = (e: unknown) => e instanceof ValueError || e instanceof SyntaxError

// d[k]: a dict's value, KeyError when it has none, TypeError when it is no dict
export function key(d: unknown, k: string): unknown {
  if (!isDict(d)) throw new TypeError(`${typeof d} is not subscriptable`)
  if (!(k in d)) throw new KeyError(k)
  return d[k]
}

// float(v): a number, a bool, or a number's words ("5", " 2.5 ", "1e3", "inf"); anything else throws, as Python's does
export function pyFloat(v: unknown): number {
  if (typeof v === 'number') return v
  if (typeof v === 'boolean') return v ? 1 : 0
  if (typeof v === 'string') {
    const s = v.trim()
    const digits = '\\d(?:_?\\d)*'
    if (new RegExp(`^[+-]?(?:${digits}(?:\\.(?:${digits})?)?|\\.${digits})(?:[eE][+-]?${digits})?$`).test(s)) {
      return Number(s.replace(/_/g, ''))
    }
    const word = s.toLowerCase().replace(/^[+-]/, '')
    if (word === 'inf' || word === 'infinity') return s.startsWith('-') ? -Infinity : Infinity
    if (word === 'nan') return Number.NaN
    throw new Error(`could not convert string to float: '${v}'`)
  }
  throw new Error('float() argument must be a string or a number')
}

// f"{x:.<d>f}": the number rounded as Python rounds it, its sign kept on a zero ("-0.0")
export function fixed(x: number, d: number): string {
  if (!Number.isFinite(x)) return Number.isNaN(x) ? 'nan' : x > 0 ? 'inf' : '-inf'
  const r = round(x, d)
  const s = Math.abs(r).toFixed(d)
  return r < 0 || Object.is(r, -0) || (r === 0 && x < 0) ? '-' + s : s
}

// f"{x:g}": six significant digits, no trailing zeros; an exponent below 1e-4 and from 1e6
export function g(x: number): string {
  if (!Number.isFinite(x)) return Number.isNaN(x) ? 'nan' : x > 0 ? 'inf' : '-inf'
  if (x === 0) return Object.is(x, -0) ? '-0' : '0'
  const bare = (s: string) => (s.includes('.') ? s.replace(/0+$/, '').replace(/\.$/, '') : s)
  const [mantissa = '', e = '0'] = x.toExponential(5).split('e')
  const exp = Number(e)
  if (exp < -4 || exp >= 6) return bare(mantissa) + 'e' + (exp < 0 ? '-' : '+') + pad(Math.abs(exp))
  return bare(fixed(x, 5 - exp))
}

// "%<w>s" and "%-<w>s"
export const right = (s: string, w: number) => s.padStart(w)
export const left = (s: string, w: number) => s.padEnd(w)

// timedelta(seconds=x) in microseconds: the whole seconds exact, the rest to the nearest microsecond, a half to the even
export function secondsUs(x: number): number {
  const whole = Math.trunc(x)
  const frac = x - whole
  let us = whole * SECOND
  if (frac === 0) return us
  const scaled = frac * SECOND
  const part = Math.trunc(scaled)
  const rest = scaled - part
  us += part
  if (rest) {
    const a = Math.abs(rest)
    let r = Math.floor(a)
    if (a - r >= 0.5) r += 1                         // C's round(): a half away from 0
    let near = rest < 0 ? -r : r
    if (Math.abs(near - rest) === 0.5) {             // a half: to the even one
      const odd = Math.abs(us % 2)
      near = 2 * Math.round((rest + odd) * 0.5) - odd
    }
    us += near
  }
  return us
}

// A span over n (timedelta / n): to the microsecond, a half to the even one
export function divided(us: number, n: number): number {
  const q = Math.floor(us / n)
  const r = us - q * n
  return 2 * r > n || (2 * r === n && q % 2 !== 0) ? q + 1 : q
}

// span.total_seconds()
export const seconds = (us: number) => us / SECOND

// datetime.fromtimestamp(t) of a float of seconds (os.stat's st_mtime), in microseconds: its fraction to the nearest
// microsecond, a half to the even one
export function fromTimestamp(t: number): number {
  let whole = t < 0 ? Math.ceil(t) : Math.floor(t)
  let frac = (t - whole) * SECOND
  const near = Math.round(frac)
  frac = Math.abs(frac - Math.trunc(frac)) === 0.5 ? 2 * Math.round(frac / 2) : near
  if (frac >= SECOND) [frac, whole] = [frac - SECOND, whole + 1]
  else if (frac < 0) [frac, whole] = [frac + SECOND, whole - 1]
  return whole * SECOND + frac
}

// A moment read from ISO words, and the zone it was written in: minutes east of UTC, null when it names none (naive)
export type Moment = { us: number; zone: number | null }

// datetime.fromisoformat(text): YYYY-MM-DD, then a time HH[:MM[:SS[.fff|.ffffff]]] and a zone ±HH:MM; `z`: "Z" read as
// +00:00 first (usage.py's parse()); null when Python would not read it
export function parseIso(text: unknown, z = true): Moment | null {
  if (typeof text !== 'string') return null
  const s = z ? text.replace(/Z/g, '+00:00') : text
  const m = /^(\d{4})-(\d\d)-(\d\d)(?:.(\d\d)(?::(\d\d)(?::(\d\d)(?:\.(\d{3}|\d{6}))?)?)?([+-])?(?:(\d\d):(\d\d)(?::(\d\d)(?:\.(\d{6}))?)?)?)?$/su.exec(s)
  if (!m || (!!m[8] !== (m[9] !== undefined))) return null
  const [y, mo, d, h, mi, se] = [m[1], m[2], m[3], m[4], m[5], m[6]].map((v) => Number(v ?? 0)) as [number, number, number, number, number, number]
  const frac = m[7] ? Number(m[7].padEnd(6, '0')) : 0
  if (!m[8]) return { us: new Date(y, mo - 1, d, h, mi, se).getTime() * 1000 + frac, zone: null }
  const zone = (m[8] === '-' ? -1 : 1) * (Number(m[9]) * 60 + Number(m[10]))
  const zoneUs = (m[8] === '-' ? -1 : 1) * (Number(m[11] ?? 0) * SECOND + Number(m[12] ?? 0))
  return { us: Date.UTC(y, mo - 1, d, h, mi, se) * 1000 + frac - zone * MINUTE - zoneUs, zone }
}

// The moment alone, or null
export const parse = (text: unknown): number | null => parseIso(text)?.us ?? null

// This Mac's zone at a moment, in minutes east of UTC
export const localZone = (us: number) => -new Date(Math.floor(us / 1000)).getTimezoneOffset()

// The clock at a moment in a zone (null: this Mac's), as UTC fields
function wall(us: number, zone: number | null) {
  const z = zone ?? localZone(us)
  const at = new Date(Math.floor(us / 1000) + z * 60000)
  const micro = ((us % SECOND) + SECOND) % SECOND
  return { y: at.getUTCFullYear(), mo: at.getUTCMonth() + 1, d: at.getUTCDate(), h: at.getUTCHours(),
    mi: at.getUTCMinutes(), s: at.getUTCSeconds(), micro, day: at.getUTCDay(), zone: z }
}

// datetime.isoformat() of a moment written in `zone` (minutes east of UTC; 'local': this Mac's then; 'naive': none):
// 2026-10-19T05:00:00.060514+00:00, the fraction only when there is one
export function isoformat(us: number, zone: number | 'local' | 'naive' = 0): string {
  const w = wall(us, zone === 'local' || zone === 'naive' ? null : zone)
  const time = `${w.y}-${pad(w.mo)}-${pad(w.d)}T${pad(w.h)}:${pad(w.mi)}:${pad(w.s)}` + (w.micro ? '.' + pad(w.micro, 6) : '')
  if (zone === 'naive') return time
  const sign = w.zone < 0 ? '-' : '+'
  return time + sign + pad(Math.floor(Math.abs(w.zone) / 60)) + ':' + pad(Math.abs(w.zone) % 60)
}

// strftime of a moment in `zone` (null: this Mac's time, as .astimezone()): %a %d %H %M %S %Y %m
export function strftime(us: number, format: string, zone: number | null = null): string {
  const w = wall(us, zone)
  const fields: Record<string, string> = { a: DAYS[w.day]!, d: pad(w.d), H: pad(w.h), M: pad(w.mi), S: pad(w.s),
    Y: String(w.y), m: pad(w.mo) }
  return format.replace(/%([adHMSYm])/g, (_, k: string) => fields[k]!)
}

// The date of a moment on this Mac, as a day number (days since 1970-01-01): dates compare and step by it
export function localDay(us: number): number {
  const w = wall(us, null)
  return Date.UTC(w.y, w.mo - 1, w.d) / 86400000
}

// date.weekday() of a day number: Monday 0 to Sunday 6
export const weekday = (day: number) => (((day + 3) % 7) + 7) % 7

// This Mac's midnight of a moment's date, as a moment
export function localMidnight(us: number): number {
  const w = wall(us, null)
  return new Date(w.y, w.mo - 1, w.d).getTime() * 1000
}
