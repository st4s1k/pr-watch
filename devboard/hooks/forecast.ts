// Where the 5-hour window and the week run out down the three queues (the maintainer, 2026-10-10: the queued items
// "that might not make it into the current claude session limits", "or just fading them", then "yes" to fading them
// under a dim line). Each item costs what builds of its size and kind cost (its `cost`, reader/expected.ts), once per
// part left; the one being built what it still needs: its cost less what it spent, and once past it a quarter of it
// more. The runners take their items in turn (the first of each queue, then the second of each, ...), the costs added
// up in that order against what is left of the window and of the week, in M units by usage.py's calibration; a
// runner stopped, off or paused by you takes none (lists.ts). With the gate on, the week's line is where builds pause
// (the calendar plus its points), not the week's end: the gate looks before a build starts, so a build started under
// it runs to its end. Pure, no $.
import { gateOf } from './gate.ts'
import type { QueueKey } from './lists.ts'
import type { QueueItem, Usage } from './model.ts'

// A line over the first item a limit does not reach (its place in its list), its words, and what the items under it
// wait for: the window (dim) or the week (fainter)
export type Cut = { at: number; words: string; faint: 'window' | 'week' }
export type Cuts = Record<QueueKey, Cut[]>
// gate: what it stops is a build's start (the gate), not a build midway (the window, the week's end)
type Limit = { left: number; words: string; faint: Cut['faint']; gate?: boolean }

const TURNS: QueueKey[] = ['queue', 'bugs', 'tools']   // the runners, in the order their turns are counted
const NONE = (): Cuts => ({ queue: [], bugs: [], tools: [] })

// What an item still costs, M units: a waiting one its cost for each part left; the one being built its cost less
// what it spent (at least a quarter of its cost), and the parts after it
export function need(i: QueueItem) {
  const cost = i.cost || 0
  const parts = i.parts ? Math.max(1, i.parts.total - i.parts.shipped) : 1
  return (i.building ? Math.max(cost - (i.spent || 0), cost / 4) : cost) + (parts - 1) * cost
}

// "Mon 12 08:00" as "Mon 08:00"
const day = (resets: string) => resets.replace(/^(\w+) \d+ /, '$1 ')

// What is left of the window and of the week, M units, and the words of each one's line; none for one not calibrated
export function limits(u: Usage | null | undefined): Limit[] {
  if (!u) return []
  const found: Limit[] = []
  if (u.window_unit) {
    const left = Math.max(0, Math.round(100 - u.window))
    const resets = /^\d\d:\d\d$/.test(u.window_resets) ? 'window resets ' + u.window_resets : 'the window runs out here'   // "none open"
    found.push({ left: (100 - u.window) * u.window_unit, faint: 'window', words: resets + ' · ≈ ' + left + ' % left' })
  }
  if (u.week_unit) {
    const g = gateOf(u)
    const pace = g.pauses && g.pause! < 100
    found.push({ left: ((pace ? g.pause! : 100) - u.week) * u.week_unit, faint: 'week', gate: pace,
      words: pace ? "builds pause here for the week's pace" + (u.gate_opens ? ' · no pause from ' + u.gate_opens : '')
        : 'the week runs out here' + (u.week_resets ? ' · resets ' + day(u.week_resets) : '') })
  }
  return found
}

// Each queue's lines: the window's over the first item it does not reach, the week's over the first the week does
// not reach; the window's left out when the week's comes first or on the same item. None when everything fits, or
// with no cost known
export function cuts(lists: Record<QueueKey, QueueItem[]>, u: Usage | null | undefined): Cuts {
  const found = NONE()
  const turns: { lane: QueueKey; at: number; before: number; after: number; building: boolean }[] = []
  const most = Math.max(...TURNS.map((l) => lists[l].length))
  let sum = 0
  for (let at = 0; at < most; at++) {
    for (const lane of TURNS) {
      const i = lists[lane][at]
      if (i) turns.push({ lane, at, before: sum, after: (sum += need(i)), building: i.building })
    }
  }
  if (!sum) return found
  for (const limit of limits(u)) {
    const stops = (t: (typeof turns)[number]) => (limit.gate ? !t.building && t.before > limit.left : t.after > limit.left)
    const from = turns.findIndex(stops)
    if (from < 0) continue
    for (const lane of TURNS) {
      const first = turns.slice(from).find((t) => t.lane === lane && stops(t))
      if (first) found[lane].push({ at: first.at, words: limit.words, faint: limit.faint })
    }
  }
  for (const lane of TURNS) {
    const [window, week] = [found[lane].find((c) => c.faint === 'window'), found[lane].find((c) => c.faint === 'week')]
    if (window && week && week.at <= window.at) found[lane] = [week]
  }
  return found
}

// How faint the item at <at> is: under the week's line, the window's, or neither
export function faintAt(lines: Cut[], at: number): Cut['faint'] | null {
  const over = lines.filter((c) => c.at <= at)
  return over.length ? over[over.length - 1]!.faint : null
}
