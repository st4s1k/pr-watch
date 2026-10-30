// The cases the Rust chart numbers (src/chart.rs) must agree with: each a read's usage with some gate settings changed,
// and what the terminal board's model (dayroom.ts, keepsteps.ts, budget.ts, dayview.ts) makes of it: the room, the steps,
// the plan and each day, the days with only the fields the window reads. Run from dev/board-window:
//   TZ=Europe/Chisinau node fixtures/agree.mjs > fixtures/agree.json
// tests/chart.rs reads them.
import { readFileSync } from 'node:fs'
import { budgetPlan } from '../../devboard/hooks/budget.ts'
import { roomOf, withNext } from '../../devboard/hooks/dayroom.ts'
import { dayOf, offered } from '../../devboard/hooks/dayview.ts'
import { keepSteps } from '../../devboard/hooks/keepsteps.ts'

const read = JSON.parse(readFileSync(new URL('./read.json', import.meta.url), 'utf8'))
const cases = [
  ['auto daily', {}],
  ['share', { gate_mode: 'share', gate_keep: 20 }],
  ['paused week', { gate_mode: 'budget', gate_budget: 15 }],
  ['budget under its line', { gate_mode: 'budget', gate_budget: 40 }],
  ['auto', { gate_mode: 'auto' }],
  ['rate', { gate_mode: 'rate' }],
  ['work days', { gate_mode: 'workdays', gate_keep: 30 }],
  ['calendar', { gate_mode: 'calendar' }],
  ['calendar, resume off', { gate_mode: 'calendar', gate_resume: false, gate_held: false, gate_points: 0 }],
]

// A day with the fields the window reads
const pick = (d) => d && { today: d.today, from: d.from, to: d.to, start: d.start, high: d.high, base: d.base, used: d.used,
  calendar: d.calendar, cross: d.cross, zig: d.zig, room: d.room, ring: d.ring, keep: d.keep,
  builds: d.builds && { line: d.builds.line, used: d.builds.used, dot: d.builds.dot }, who: d.who, allowed: d.allowed }

const made = cases.map(([name, set]) => {
  const r = { ...read, usage: { ...read.usage, ...set } }
  const room = roomOf(r)
  const u = withNext(r.usage, room)
  const { builds: _builds, ...plan } = budgetPlan(u.series, u) ?? {}
  const days = offered(u.series).map((d) => pick(dayOf(u.series, u, room, d.start)))
  return { name, usage: set, room, steps: keepSteps(u.series, u), plan, days }
})
process.stdout.write(JSON.stringify(made) + '\n')
