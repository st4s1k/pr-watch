// Where the week runs out down the build queue: the first part of "The queues fade the items the 5-hour window or the
// week will not reach" (work.md), built by hand on 2026-10-10 with the week at 95 % (the maintainer: "go" to the
// slim one, without tests). Each waiting item costs the usual build (the middle of the last builds, M units); the one
// being built what it still needs: the usual less what it spent so far, and once past the usual a quarter of it more,
// so the line moves as it runs. Against what is left of the week (100 − its %, in M units by usage.py's calibration).
// Only the build runner's queue: the bug and tools runners, the 5-hour window and each item's own estimate by size
// come with the rest of the item. Pure, no $.
import type { BoardData } from './model.ts'

// The first item the week does not reach (its place in the queue) and the line drawn over it
export type Cut = { at: number; words: string }

export function weekCut(d: BoardData | null): Cut | null {
  const items = d?.queue?.next || [], u = d?.usage, usual = d?.usual_build || 0
  if (!u || !u.week_unit || !usual || !items.length) return null
  let left = (100 - u.week) * u.week_unit
  const spent = d?.building?.cost || 0
  for (let k = 0; k < items.length; k++) {
    left -= items[k]!.building ? Math.max(usual - spent, usual / 4) : usual
    if (left < 0) return { at: k, words: 'the week runs out here' + (u.week_resets ? ' · resets ' + u.week_resets.replace(/^(\w+) \d+ /, '$1 ') : '') }
  }
  return null
}
