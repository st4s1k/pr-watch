// The maintainer's average work day, for the "auto" choice of "Builds may use" (the maintainer, 2026-10-15: "is there an
// auto mode as well that calculates how much to distribute in percentages"): the last 28 whole days before today (this
// Mac's time), Monday to Friday, the replies that are not the runners' (their own sessions and PR Watch's), in % of the
// week. Worked out once a day and kept in usage/usage-workday.json, so the gate does not read 4 weeks of logs at each ask.
// Pure: learned() is given the file's text and says what to write.
import { DEFAULTS as BOARD } from '../devboard/hooks/reader/gatemode.ts'
import { isRunner, type Row } from './builds.ts'
import { HOUR, localDay, localMidnight, strftime, weekday } from './py.ts'

export const DAYS = 28                               // the weeks it learns from
const WORK_DAYS = 5                                  // Mon-Fri: weekday() under it
const DONE = 0.9                                     // the day's use is done when this much of it is spent

// The work day (% of the week) and the usual end of day (hours) the gate works with
export type Workday = { day: number; end: number }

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

// Your usual end of day, in hours: for each Mon-Fri of the last 28 days before today with use of your own (not the
// runners'), the hour of the first reply by which 90 % of that day's units are spent, averaged. null with no such day
export function endHour(rows: Row[], root: string, ids: Set<string>, now: number): number | null {
  const today = localDay(now)
  const days = new Map<number, Row[]>()
  for (const r of rows) {
    const day = localDay(r.at)
    if (day < today - DAYS || day >= today || weekday(day) >= WORK_DAYS || isRunner(r.path, root, ids)) continue
    days.set(day, [...(days.get(day) ?? []), r])
  }
  const ends: number[] = []
  for (const mine of days.values()) {
    const total = mine.reduce((sum, r) => sum + r.units, 0)
    if (total <= 0) continue
    let spent = 0
    for (const r of [...mine].sort((a, b) => a.at - b.at)) {
      spent += r.units
      if (spent >= DONE * total) {
        ends.push((r.at - localMidnight(r.at)) / HOUR)
        break
      }
    }
  }
  return ends.length ? ends.reduce((sum, h) => sum + h, 0) / ends.length : null
}

// The work day (%) and the usual end of day as of today: the file's (`kept`, its text) when it is from today's date (this
// Mac's time) and has a day or none learned (a file without an end gives 18:00), else `compute()`'s; `write` gets the
// file's new text when it has a day or an end
export function learned(now: number, kept: string | null, compute: () => { day: number | null; end: number | null },
  write: (text: string) => void): { day: number | null; end: number } {
  const today = strftime(now, '%Y-%m-%d')
  try {
    const file = JSON.parse(kept ?? '')
    if (file.date === today && (typeof file.day === 'number' || file.day === null)) return { day: file.day, end: typeof file.end === 'number' ? file.end : BOARD.dayEnd }
  } catch {}
  const { day, end } = compute()
  const found = { day, end: end ?? BOARD.dayEnd }
  if (day !== null || end !== null) write(JSON.stringify({ date: today, ...found }))
  return found
}
