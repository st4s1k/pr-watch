// The red "builds stop" line as a staircase (the maintainer, 2026-10-27: "shouldn't it be a staircase?"): in work days and
// auto (daily) the share kept for you drops by one work day each time a work day ends (your usual end of day, workday.ts),
// so the line steps up there: the week's start, then each Mon-Fri's end hour. One rule for every height: 100 less the
// day's share times the work days left then (reader/gatemode.ts workdaysLeft). Share mode is one flat step. x in % of the
// week's time, y in % of the week used, as the window's week chart (board-window/src/weekchart.rs). Pure, no $.
import { dayEndOf, keepLine, modeNow } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { DEFAULTS, workdaysLeft } from './reader/gatemode.ts'
import { iso } from './reader/clock.ts'

const WEEK_MS = 7 * 24 * 3600 * 1000

export type Step = { from: number; to: number; y: number }

// The week's steps, left to right; null when no share is kept
export function keepSteps(s: WeekSeries, u: Usage): Step[] | null {
  const flat = keepLine(u)
  if (flat == null) return null
  const [start, reset, mode] = [iso(s.start), iso(u.pace_line?.to), modeNow(u)]
  if (!start || !reset || (mode !== 'workdays' && mode !== 'auto-daily')) return [{ from: 0, to: 100, y: flat }]
  const share = mode === 'workdays' ? u.gate_keep_day ?? DEFAULTS.keepDay : u.gate_auto_day ?? DEFAULTS.keepDay
  const end = dayEndOf(u)
  const breaks = [start.getTime()]
  for (let d = 0; d <= 7; d++) {
    const day = new Date(start.getFullYear(), start.getMonth(), start.getDate() + d, 0, 0, Math.ceil(end * 3600))   // the end hour, to the second
    if (day.getDay() >= 1 && day.getDay() <= 5 && day.getTime() > start.getTime() && day.getTime() < start.getTime() + WEEK_MS) breaks.push(day.getTime())
  }
  const x = (t: number) => ((t - start.getTime()) / WEEK_MS) * 100
  const steps: Step[] = []
  breaks.forEach((t, i) => {
    const y = 100 - Math.min(100, share * workdaysLeft(new Date(t), reset, end))
    const last = steps[steps.length - 1]
    if (last && last.y === y) last.to = i + 1 < breaks.length ? x(breaks[i + 1]!) : 100
    else steps.push({ from: i === 0 ? 0 : x(t), to: i + 1 < breaks.length ? x(breaks[i + 1]!) : 100, y })
  })
  return steps
}

// The steps within `from` to `to` (x, as the week chart), cut to it: the Day view's
export const stepsIn = (steps: Step[] | null, from: number, to: number): Step[] | null =>
  steps && steps.filter((st) => st.to > from && st.from < to).map((st) => ({ from: Math.max(st.from, from), to: Math.min(st.to, to), y: st.y }))
