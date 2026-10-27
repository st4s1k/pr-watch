// Who used the week, split for the Day view (the maintainer, 2026-10-21, to mockups/usage-modes panels 6, 7 and 11: "all
// looks good"): the builds', PR Watch's and your sessions' use as three bands, bottom to top, counted from 0 at the day's
// first hour; and each hour of the day by who, for the strip under the chart. Your sessions are the rest: all use less
// the builds' and PR Watch's, never under 0. x in % of the week's time, y in % of the week used. Pure, no $.
import { heightAt, type At } from './chart.ts'
import type { WeekSeries } from './model.ts'

export type Who = { builds: number; prwatch: number; sessions: number }
export type WhoAll = Who & { all: number }
const HOURS = 24

const course = (path: At[] | undefined, x: number) => (path?.length ? heightAt(path, x) : 0)
const mostOf = (rows: WhoAll[]): WhoAll => ({ builds: Math.max(...rows.map((r) => r.builds)), prwatch: Math.max(...rows.map((r) => r.prwatch)),
  sessions: Math.max(...rows.map((r) => r.sessions)), all: Math.max(...rows.map((r) => r.all)) })

// Each who's use at `x`: the builds' and PR Watch's courses and the rest; null where PR Watch's use was not said as a
// course (an older usage.ts gave one number): no bands then
export function who(s: WeekSeries, x: number): WhoAll | null {
  if (!Array.isArray(s.prwatch)) return null
  const all = heightAt(s.points, x)
  const [builds, prwatch] = [course(s.builds, x), course(s.prwatch, x)]
  return { builds, prwatch, sessions: Math.max(0, all - builds - prwatch), all }
}

// The day from `from` to `to`: the bands (cumulative from 0 at `from`: builds, then PR Watch on top of them, then all
// use), each hour's use by who (and all), the day's total and its most in an hour by who. Null without PR Watch's course
export function dayWho(s: WeekSeries, from: number, to: number) {
  if (!Array.isArray(s.prwatch)) return null
  const last = s.points[s.points.length - 1]![0]
  const xs = [from, ...s.points.map(([x]) => x).filter((x) => x > from && x < to), ...(last >= to ? [to] : [])]
  const start = who(s, from)!
  const rise = (x: number) => ({ b: who(s, x)!.builds - start.builds, p: who(s, x)!.prwatch - start.prwatch, a: who(s, x)!.all - start.all })
  const band = (top: (r: ReturnType<typeof rise>) => number): At[] => xs.map((x) => [x, top(rise(x))])
  const hour = (to - from) / HOURS
  const rows: WhoAll[] = Array.from({ length: HOURS }, (_, h) => {
    const [a, b] = [who(s, from + h * hour)!, who(s, from + (h + 1) * hour)!]
    const [builds, prwatch, all] = [b.builds - a.builds, b.prwatch - a.prwatch, b.all - a.all]
    return { builds, prwatch, sessions: Math.max(0, all - builds - prwatch), all }
  })
  const sum = (key: keyof WhoAll) => rows.reduce((n, r) => n + r[key], 0)
  const total: WhoAll = { builds: sum('builds'), prwatch: sum('prwatch'), sessions: sum('sessions'), all: sum('all') }
  return {
    bands: { builds: band((r) => Math.min(r.b, r.a)), prwatch: band((r) => Math.min(r.b + r.p, r.a)), all: band((r) => r.a) },
    hours: rows, total, most: mostOf(rows),
  }
}

// What the week allows on a day from `from` to `to`, when `used` of it is used at `from`: what is left of it over the
// days left (89.0 % left over 6 days: 14.8 % that day)
export const allowedDay = (used: number, from: number, to: number) => (100 - used) / ((100 - from) / (to - from))
