// The chart's numbers the board window draws, made by this model from a read (the maintainer, 2026-10-29: the chart's
// numbers come in the read for now; computed in Rust is board-window-2): where builds stop (keepsteps.ts), the builds'
// line and the week from now (budget.ts), the gate's room for the next build (dayroom.ts), and each day the week
// chart offers (dayview.ts). Pure, no $.
import { budgetPlan } from './budget.ts'
import { roomOf, withNext } from './dayroom.ts'
import { dayOf, offered } from './dayview.ts'
import { keepSteps } from './keepsteps.ts'
import type { BoardData } from './model.ts'

export function chartOf(read: BoardData) {
  const room = roomOf(read)
  const u = withNext(read.usage!, room)
  const s = u.series!
  const { builds: _builds, ...plan } = budgetPlan(s, u) ?? {}
  const days = offered(s).map((d) => dayOf(s, u, room, d.start))
  return { steps: keepSteps(s, u), plan, room, days }
}
