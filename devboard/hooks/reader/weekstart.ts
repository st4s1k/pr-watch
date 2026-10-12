// Where the week the Usage card counts begins, as usage/usage.py's line_start(): its weekly reset (usage.py's
// calibration beside it, moved on in whole weeks) less 7 days, or a refill in this week (state/usage-refill.json: the
// plan's Full reset, the % counts from it); null with no calibration.
import { iso } from './clock.ts'
import { asRecord, readJson, type Io } from './io.ts'
import type { Files } from './paths.ts'

const WEEK_MS = 7 * 24 * 3600 * 1000

// The same reset, give or take its seconds: Anthropic's time moves a little between readings (usage.py's same_reset)
export const sameReset = (a: number, b: number) => Math.abs(a - b) < 3600 * 1000

export const calibrationOf = (f: Files) => f.usagePy.replace(/usage\.py$/, 'usage-calibration.json')

export async function weekStart(io: Io, f: Files): Promise<Date | null> {
  const reset = iso(asRecord(await readJson(io, calibrationOf(f))).week_reset)
  if (!reset) return null
  const now = io.now.getTime()
  let at = reset.getTime()
  while (at <= now) at += WEEK_MS
  while (at - WEEK_MS > now) at -= WEEK_MS
  const refill = asRecord(await readJson(io, f.at('usage-refill.json')))
  const from = iso(refill.at), same = iso(refill.week_reset)
  if (from && same && sameReset(same.getTime(), at) && from.getTime() <= now) return from
  return new Date(at - WEEK_MS)
}
