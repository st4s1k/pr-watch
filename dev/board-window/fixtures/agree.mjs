// The cases the Rust chart numbers (src/chart.rs) must agree with: each a read's usage with some gate settings changed,
// and what the terminal board's model (keepsteps.ts, budget.ts) makes of it. Run from dev/board-window:
//   TZ=Europe/Chisinau node fixtures/agree.mjs > fixtures/agree.json
// tests/chart.rs reads them.
import { readFileSync } from 'node:fs'
import { budgetPlan } from '../../devboard/hooks/budget.ts'
import { roomOf, withNext } from '../../devboard/hooks/dayroom.ts'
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
]

const made = cases.map(([name, set]) => {
  const r = { ...read, usage: { ...read.usage, ...set } }
  const room = roomOf(r)
  const u = withNext(r.usage, room)
  const { builds: _builds, ...plan } = budgetPlan(u.series, u) ?? {}
  return { name, usage: set, room, steps: keepSteps(u.series, u), plan }
})
process.stdout.write(JSON.stringify(made) + '\n')
