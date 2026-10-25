// The API credit's spending laid on the Usage card's week (the maintainer, 2026-10-24: "gotta visualize cloud or api
// usage in chart somehow"; mockup B): the dollars of each hour on the chart's own axis (x in % of the week), the week's
// sum, one sum a day for the one-row bar, and the words "API credit  $12.40 this week · $40.10 since on · Billing ↗".
// Pure, no $; reader/apicredit.ts reads the sessions.
import { BILLING, money } from './apicredit.ts'
import { WEEK_MS } from './curve.ts'
import { HOUR_MS } from './dayview.ts'
import type { ApiCredit, Usage } from './model.ts'
import { iso } from './reader/clock.ts'
import type { Seg, TextSeg } from './text.ts'

const DAY_MS = 24 * HOUR_MS
const BLOCKS = '▁▂▃▄▅▆▇█'

// When the week started (ms): what the hours say, else a week before where the calendar ends; null when neither is known
export function weekStartOf(u: Usage): number | null {
  const start = iso(u.series?.start)
  if (start) return start.getTime()
  const end = iso(u.pace_line?.to)
  return end ? end.getTime() - WEEK_MS : null
}

// The sessions within the week that starts at `start`
const inWeek = (c: ApiCredit, start: number) => c.sessions.filter((s) => s.at >= start && s.at < start + WEEK_MS)

// Each hour that had spending: its x in % of the week and its dollars, summed per hour (from the epoch: the clock going
// back never puts two hours in one), in time order
export function hoursOf(c: ApiCredit, start: number): { x: number; usd: number }[] {
  const sums = new Map<number, number>()
  for (const s of inWeek(c, start)) {
    const hour = Math.floor(s.at / HOUR_MS) * HOUR_MS
    sums.set(hour, (sums.get(hour) ?? 0) + s.usd)
  }
  return [...sums].sort((a, b) => a[0] - b[0]).map(([hour, usd]) => ({ x: ((hour - start) / WEEK_MS) * 100, usd }))
}

// The week's dollars, and each day's (Monday first)
export const weekSpent = (c: ApiCredit, start: number) => inWeek(c, start).reduce((sum, s) => sum + s.usd, 0)
export const daysOf = (c: ApiCredit, start: number): number[] =>
  Array.from({ length: 7 }, (_, d) => inWeek(c, start).filter((s) => s.at >= start + d * DAY_MS && s.at < start + (d + 1) * DAY_MS)
    .reduce((sum, s) => sum + s.usd, 0))

// Shown when the week's start is known and the switch is on or something was spent this week
export const shows = (on: boolean, c: ApiCredit | undefined, start: number | null): c is ApiCredit =>
  !!c && start != null && (on || weekSpent(c, start) > 0)

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })

// "API credit  $12.40 this week", "$40.10 since on", "Billing ↗": the dollars of the week, and all since the switch went on
export const creditParts = (c: ApiCredit, start: number): Seg[][] => [[grey('API credit  '), { t: money(weekSpent(c, start)) + ' this week', b: true }],
  [{ t: money(c.spent) + ' since on', b: true }], [{ t: 'Billing ↗', c: 'permission', href: BILLING }]]

// One block a day, its height that day's dollars against the most (all the lowest with none)
export function dayBlocks(days: number[]): string {
  const most = Math.max(...days)
  return days.map((v) => BLOCKS[most > 0 ? Math.round((v / most) * 7) : 0]).join('')
}
