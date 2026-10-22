// The maintainer's average work day, for the "auto" choice of "Builds may use" (the maintainer, 2026-10-15: "is there an
// auto mode as well that calculates how much to distribute in percentages"): the last 28 whole days before today (this
// Mac's time), Monday to Friday, the replies that are not the runners' (their own sessions and PR Watch's), in % of the
// week. Worked out once a day and kept in usage/usage-workday.json, so the gate does not read 4 weeks of logs at each ask.
// Pure: learned() is given the file's text and says what to write.
import { isRunner, type Row } from './builds.ts'
import { localDay, strftime, weekday } from './py.ts'

export const DAYS = 28                               // the weeks it learns from
const WORK_DAYS = 5                                  // Mon-Fri: weekday() under it

// The average work day in % of the week: the units of `rows` that are not the runners' (`ids`, builds.ts), on Mon-Fri
// of the last 28 days before today, over `perPct` (units in 1 % of the week), over the work days counted from the first
// row's date (at most 28 days back). null with no rows there or no `perPct`
export function average(rows: Row[], root: string, ids: Set<string>, perPct: number | null, now: number): number | null {
  const today = localDay(now)
  const first = today - DAYS
  const seen = rows.filter((r) => first <= localDay(r.at) && localDay(r.at) < today)
  if (!seen.length || !perPct) return null
  const begin = seen.reduce((low, r) => Math.min(low, localDay(r.at)), Infinity)
  let days = 0
  for (let i = 0; i < today - begin; i++) if (weekday(begin + i) < WORK_DAYS) days += 1
  const spent = seen.reduce((sum, r) => (weekday(localDay(r.at)) < WORK_DAYS && !isRunner(r.path, root, ids) ? sum + r.units : sum), 0)
  return days ? spent / perPct / days : null
}

// The work day (%) as of today: the file's (`kept`, its text) when it is from today's date (this Mac's time), else
// `compute()`'s; `write` gets the file's new text when that is a number
export function learned(now: number, kept: string | null, compute: () => number | null, write: (text: string) => void): number | null {
  const today = strftime(now, '%Y-%m-%d')
  try {
    const file = JSON.parse(kept ?? '')
    if (file.date === today && typeof file.day === 'number') return file.day
  } catch {}
  const day = compute()
  if (day !== null) write(JSON.stringify({ date: today, day }))
  return day
}
