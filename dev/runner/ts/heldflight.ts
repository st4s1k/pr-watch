// What a pause costs the tools build in flight: at Resume the seconds it was held go into state/tools-flight.json
// (held.<stage>), so the dev board's clock for that stage goes on from where it stopped (the maintainer, 2026-10-17:
// "build is paused why does it show 1178 min building?"). The board stops the clock itself while the pause lasts.
import { iso } from '../../devboard/hooks/reader/clock.ts'
import { ALL } from '../../devboard/hooks/reader/holds.ts'
import { holdsOf, type ControlWorld } from './control.ts'

type Held = Pick<ControlWorld, 'read' | 'write' | 'there' | 'now'>
const TOOLS_HOLDS = [ALL, 'tools']                       // the top line's Pause and the tools runner's own

// When the tools build was held: the earlier of the two Pauses, else null. Read before Resume takes one away
export function heldStart(w: Held): Date | null {
  const { paused } = holdsOf(w).holds
  const times = TOOLS_HOLDS.map((n) => iso((paused[n] ?? '').trim())).filter((t): t is Date => !!t)
  return times.length ? new Date(Math.min(...times.map((t) => t.getTime()))) : null
}

// Called after Resume took its Pause away: when no Pause holds the tools any more, the time since <start> is added
export function addHeld(w: Held, start: Date | null) {
  if (!start || TOOLS_HOLDS.some((n) => n in holdsOf(w).holds.paused)) return
  try {
    const record = JSON.parse(w.read('tools-flight.json'))
    if (!record || typeof record !== 'object' || !record.stage) return
    const held = { ...(record.held || {}) }
    held[record.stage] = (Number(held[record.stage]) || 0) + Math.max(0, Math.round((w.now().getTime() - start.getTime()) / 1000))
    w.write('tools-flight.json', JSON.stringify({ ...record, held }, null, 1) + '\n')
  } catch { /* no flight record: nothing to count */ }
}
