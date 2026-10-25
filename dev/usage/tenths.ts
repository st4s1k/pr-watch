// The week's % with tenths (the maintainer, 2026-10-13: "can the extrapolated pause line time be more accurate?").
// Anthropic gives the week's % whole: a live 37 % is anywhere from 37.0 to 37.9, which alone moves the Day view's pause
// time by about half an hour either way. So each live reading keeps when the whole % last went up ("rose" in
// usage-live.json); what this Mac used since then, over the calibration's units per %, gives the tenths. Pure, no files.
import { divided, isDict, isoformat, MINUTE, pyMin, round, truthy } from './py.ts'

export const NEAR = 10 * MINUTE                      // two readings this close: the % went up about halfway between them
export const TOP = 0.9                               // held below the next whole %: a live 37 % stays 37.0 to 37.9

// When the whole % last went up: { at: ISO, to: the whole % }
export type Rose = { at: string; to: number }

// math.floor(), which fails on what is no number
function floor(x: unknown): number {
  if (typeof x !== 'number' || !Number.isFinite(x)) throw new Error('not a number')
  return Math.floor(x)
}

// When the whole % last went up, from the last reading (`was` %, read at `before`, with its own `rose`) to the new one
// (`week` %, read at `seen`): {"at": ISO, "to": the whole %}. Up: about halfway between the two when they are at most
// 10 min apart, else when it was first seen; the same whole %: the last one's `rose`; down (a new week, a refill, a
// dip): null. Moments in microseconds
export function risen(was: unknown, week: unknown, before: number, seen: number, rose: unknown): unknown {
  const [last, now] = [floor(was), floor(week)]
  if (now === last) return rose
  if (now < last) return null
  const at = 0 <= seen - before && seen - before <= NEAR ? before + divided(seen - before, 2) : seen
  return { at: isoformat(at), to: now }
}

// The live `week` with tenths: the whole % plus `units` (what this Mac used since it went up to it, rose's "at") over
// `perPct` (the calibration's units per % of the week), to one decimal, at most x.9. As it is when it is not whole,
// with no rise to this whole % seen, or no calibration; and at the limit (100 %): everything after it runs on the API
// credit, which never counts toward the week, so it stays 100
export function finer(week: number, rose: unknown, units: number, perPct: unknown): number {
  const whole = Math.floor(week)
  if (week >= 100 || week !== whole || !truthy(rose) || !isDict(rose) || rose.to !== whole || !truthy(perPct)) return week
  return round(pyMin(week + units / (perPct as number), whole + TOP), 1)
}
