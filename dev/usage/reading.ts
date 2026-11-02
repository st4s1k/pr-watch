// usage.ts's week: the live numbers /usage shows (from Anthropic, kept 5 min in usage-live.json), else the last real
// reading plus what was used since (usage-anchor.json), else the calibration's estimate (usage-calibration.json); a
// refill's moment (state/usage-refill.json), where the pace line starts again; the live week's tenths (tenths.ts). Pure.
import type { Row } from './builds.ts'
import { DAY, fixed, g, HOUR, isDict, isoformat, key, KeyError, type Moment, pyFloat, seconds, truthy } from './py.ts'
import { finer, risen } from './tenths.ts'
import { jsonOf, loadAll, moment, need, parseOr, sum, type UsageWorld, WEEK, weekRows } from './logs.ts'

// A reading of /usage's numbers as the gate takes it: its file's dict, its resets read (null: no 5 h window open)
export type Real = { raw: Record<string, unknown>; week: number; window: number | null; weekReset: Moment; windowReset: Moment | null }

// The numbers /usage shows, from Anthropic (usageworld.mjs's fetch: Claude Code's own login): {window: %, window_reset:
// ISO, week: %, week_reset: ISO}, or null. The address is the one Claude Code itself uses, not a published API: it may
// change with a Claude Code update
export async function fetched(w: UsageWorld): Promise<Record<string, unknown> | null> {
  const data = await w.fetch()
  if (!data) return null
  const [five, seven] = [(data as Record<string, unknown>).five_hour ?? null, key(data, 'seven_day')]   // a plan with no 5 h limit has none
  return { window: five ? pyFloat(key(five, 'utilization')) : null, window_reset: five ? key(five, 'resets_at') : null,
    week: pyFloat(key(seven, 'utilization')), week_reset: key(seven, 'resets_at') }
}

export const sameReset = (a: number | null, b: number | null) => Math.abs(need(a) - need(b)) < HOUR   // the same weekly reset, give or take its seconds

// The last real reading (usage-anchor.json), or null
export function lastReading(w: UsageWorld): unknown {
  try {
    return jsonOf(w.read(w.files.anchor))
  } catch {
    return null
  }
}

// A refill (the plan's Full reset): the week's % fell to under half of the `last` real reading's (more than a point),
// with the same reset time; a small dip is not one. Its moment goes to state/usage-refill.json, and the pace line starts
// again from it (the maintainer, 2026-10-07)
export function noteRefill(w: UsageWorld, reading: Record<string, unknown>, last: unknown, now: number) {
  try {
    const [week, was] = [key(reading, 'week') as number, key(last, 'week')]
    if (typeof was !== 'number') return
    if (sameReset(parseOr(reading.week_reset), parseOr(key(last, 'week_reset'))) && week < Math.min(was / 2, was - 1)) {
      w.write(w.files.refill, JSON.stringify({ at: isoformat(now), week_reset: reading.week_reset }))
    }
  } catch {}                                         // no reading before: nothing to compare
}

// A reading's dict as the gate takes it; KeyError or ValueError when it is not one
export function realOf(raw: unknown): Real {
  if (!isDict(raw)) throw new KeyError('reading')
  const [weekReset, windowReset] = [moment(key(raw, 'week_reset')), moment(key(raw, 'window_reset'))]
  if (!weekReset) throw new TypeError('no week reset')
  return { raw, week: raw.week as number, window: (raw.window ?? null) as number | null, weekReset, windowReset }
}

// The real numbers /usage shows (fetched() above), its resets read and "rose": when the week's whole % last went up
// (tenths.ts); null when they cannot be read (then the estimate below is used). Kept 5 min in usage-live.json (the
// numbers only, never the token)
export async function live(w: UsageWorld, now: number, maxAge = 300): Promise<Real | null> {
  try {
    const kept = jsonOf(w.read(w.files.live))
    if (seconds(now - need(parseOr(key(kept, 'at')))) < maxAge) return realOf(kept)
  } catch {}
  try {
    const reading = await fetched(w)
    if (!reading) return null
    const [kept, last] = [{ ...reading, at: isoformat(now) } as Record<string, unknown>, lastReading(w)]
    noteRefill(w, kept, last, now)                   // before the anchor moves on: both compare with it
    kept.rose = rise(last, kept, now)
    w.write(w.files.live, JSON.stringify(kept))
    w.write(w.files.anchor, JSON.stringify(kept))
    return realOf(kept)
  } catch {                                          // no network, logged out, the address changed: the estimate
    return null
  }
}

// When the week's whole % last went up (tenths.ts risen), from the `last` real reading to this one, read `now`; null with
// no reading before, one it cannot read, or one of another week (its rises start afresh)
export function rise(last: unknown, reading: Record<string, unknown>, now: number): unknown {
  try {
    if (!sameReset(parseOr(key(last, 'week_reset')), parseOr(key(reading, 'week_reset')))) return null
    const l = last as Record<string, unknown>
    return risen(key(l, 'week'), key(reading, 'week'), need(parseOr(key(l, 'at'))), now, l.rose ?? null)
  } catch {
    return null
  }
}

// A real reading's week with its tenths (tenths.ts finer): what this Mac used from when its whole % went up to `until`
// (now, or the reading's own time); its whole % when that rise is not known
export function withTenths(reading: Record<string, unknown>, rows: Row[], until: number, perPct: unknown): number {
  let since: number
  try {
    since = need(parseOr(key(key(reading, 'rose'), 'at')))
  } catch {
    return reading.week as number
  }
  return finer(reading.week as number, reading.rose, sum(rows, (r) => since <= r.at && r.at < until), perPct)
}

// The week with its tenths in words, after the pace: ", 37.4 % with this Mac's use since it reached 37 %" (the dev board
// reads it); nothing when it has none
export const saidTenths = (used: number, week: number) => (used !== week ? `, ${g(used)} % with this Mac's use since it reached ${fixed(week, 0)} %` : '')

// Where the pace line starts: a refill in this week (state/usage-refill.json, read each time), else the week's start
export function lineStart(w: UsageWorld, weekReset: number, now: number): number {
  try {
    const r = jsonOf(w.read(w.files.refill))
    const at = need(parseOr(key(r, 'at')))
    if (sameReset(parseOr(key(r, 'week_reset')), weekReset) && at <= now && now < weekReset) return at
  } catch {}
  return weekReset - WEEK
}

// When the live numbers cannot be read: the last real reading plus what was used since, in % (units since the reading /
// units per %). {week, weekReset, window, windowReset, since}, or null when there is no reading in this week. The 5 h
// part only while the reading's window is still open
export function fromAnchor(w: UsageWorld, rows: Row[], cal: unknown, now: number) {
  let a: Record<string, unknown>, at: number, weekReset: number, windowReset: Moment | null
  try {
    const read = jsonOf(w.read(w.files.anchor))
    if (!isDict(read)) return null
    a = read
    ;[at, weekReset, windowReset] = [need(parseOr(key(a, 'at'))), need(parseOr(key(a, 'week_reset'))), moment(key(a, 'window_reset'))]
  } catch {
    return null
  }
  if (now >= weekReset) return null                 // a new week: the calibration's estimate takes over
  const after = sum(rows, (r) => r.at >= at)
  const window = windowReset && now < windowReset.us ? (a.window as number) + after / (key(cal, 'window_per_pct') as number) : null
  const week = withTenths(a, rows, at, key(cal, 'week_per_pct'))   // the reading's tenths, then what came after it
  const more = week >= 100 ? 0 : after / (key(cal, 'week_per_pct') as number)   // at the limit: the API credit, not the week
  return { week: week + more, weekReset, window, windowReset, since: at }
}

// [week reset, window start, window reset] now, from the reset times /usage gave: the week moves on in whole weeks; a
// 5 h window starts at the first reply after the previous one ended
export function windows(rows: Row[], cal: unknown, now: number): [number, number | null, number | null] {
  let weekReset = need(parseOr(key(cal, 'week_reset')))
  while (weekReset <= now) weekReset += WEEK
  const reset = need(parseOr(key(cal, 'window_reset')))
  let [start, end] = [reset - 5 * HOUR, reset]
  const times = rows.map((r) => r.at).sort((x, y) => x - y)
  while (end <= now) {
    const later = times.find((t) => t >= end)
    if (later === undefined) return [weekReset, null, null]
    ;[start, end] = [later, later + 5 * HOUR]
  }
  return [weekReset, start, end]
}

// The live week's % with tenths (withTenths), by the calibration; `rows` the last 7 days' replies when already read. Its
// whole % with no rise seen, no calibration, or logs it cannot read
export function liveWeek(w: UsageWorld, real: Real, now: number, rows: Row[] | null): number {
  if (!truthy(real.raw.rose)) return real.week
  let perPct: unknown, rs: Row[]
  try {
    perPct = key(jsonOf(w.read(w.files.calibration)), 'week_per_pct')
    rs = rows ?? loadAll(w, now - WEEK)              // 7 days as the plain run: the same cache
  } catch {                                          // a log gone while read, two runs at once: the whole %
    return real.week
  }
  return withTenths(real.raw, rs, now, perPct)
}

// [the week's % used, its reset]: live with its tenths, else the last reading plus what was used since, else the
// calibration's estimate (after a refill, what was used since it); null with no calibration. `rows`: the last 7 days'
// replies when already read (enough: the week and its last reading are within them)
export async function weekNow(w: UsageWorld, now: number, rows: Row[] | null = null): Promise<[number, number] | null> {
  const real = await live(w, now)
  if (real) return [liveWeek(w, real, now, rows), real.weekReset.us]
  let cal: unknown
  try {
    cal = jsonOf(w.read(w.files.calibration))
  } catch {
    return null
  }
  const rs = rows ?? loadAll(w, now - 8 * DAY)
  const kept = fromAnchor(w, rs, cal, now)
  if (kept) return [kept.week, kept.weekReset]
  const [weekReset] = windows(rs, cal, now)
  const since = lineStart(w, weekReset, now)
  return [sum(rs, (r) => r.at >= since) / (key(cal, 'week_per_pct') as number), weekReset]
}

// The last 7 days' replies and the week's figure from them (weekNow()), read once for all the gate's rules
export async function weekRead(w: UsageWorld, now: number): Promise<[Row[] | null, [number, number] | null]> {
  const rows = weekRows(w, now)
  return [rows, await weekNow(w, now, rows)]
}
