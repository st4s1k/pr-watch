// What a runner used of the week, or what a build cost, in % of the week as the Usage card counts it (the maintainer,
// 2026-10-10: "I want token consumption percentages on all 3 runners"): its M units over the M units in 1 % of the
// week (usage.py's calibration), "≈ " in front while the card's numbers are an estimate. Null when not calibrated.
// Pure, no $.
import type { Usage } from './model.ts'
import { round } from './reader/clock.ts'

// Whole on the runners' line ("≈ 31 %"), with `digits` for a build ("≈ 2.1 %"); a bit under what shows: "< 1 %"
export function weekShare(units: number, u: Usage | null | undefined, digits = 0): string | null {
  if (!u?.week_unit) return null
  const pct = round(units / u.week_unit, digits)
  if (units > 0 && pct === 0) return '< ' + (digits ? (0.1 ** digits).toFixed(digits) : '1') + ' %'
  return (u.estimated ? '≈ ' : '') + pct.toFixed(digits) + ' %'
}
