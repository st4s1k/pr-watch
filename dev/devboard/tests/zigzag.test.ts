// The zig-zag (zigzag.ts): this week's usual pace, the median of its steps with use; from now it climbs to the pause
// line, waits flat for the resume line, climbs again; with no gap it rides the pause line; with the gate off, and in
// the week's last 12 h, it climbs straight on; a wait that holds now starts it flat (with no gap too), builds going
// on where that ends; no end when not before the reset; which parts ride the pause line.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { pauseLine } from '../hooks/weekchart.ts'
import { climbRate, rides, turnOf, zigzag } from '../hooks/zigzag.ts'
import { FLAT, SHIPPING } from './fixtures.ts'

const H = 100 / 168                                                               // an hour, in % of the week
const near = (n: number | null | undefined) => (n == null ? n : Math.round(n * 1e4) / 1e4)
// Every 15 minutes for 24 h: 1 % an hour, with one idle hour and one spike; then now at 30 %, the calendar at 14.3 %
const steps = Array.from({ length: 97 }, (_, k) => [k * H / 4, k < 40 ? k / 4 : k < 44 ? 10 : k === 44 ? 13 : 13 + (k - 44) / 4] as [number, number])
const S: WeekSeries = { points: [...steps, [24 * H + 0.01, 30]], from: 0, opens: 156 * H, days: [], start: '2026-10-12T07:59' }
const U: Usage = { ...SHIPPING.usage!, ...FLAT, gate_points: 20, gate_on: true, gate_gap: 5 }

test('the usual pace: the median of the 15-minute steps with use; an idle step, a spike or the short last one do not move it', () => {
  expect(near(climbRate(S))).toBe(1)
  expect([climbRate({ points: [[0, 0], [H, 0]] }), climbRate({ points: [[0, 0]] })]).toEqual([null, null])
})

test('it climbs to the pause line, waits flat for the resume line, then climbs again', () => {
  const z = zigzag({ ...S, points: [[0, 0], [H, 1], [2 * H, 2], [24 * H, 25]] }, U)!   // 1 % an hour, the pause line at 34.3 %
  const [, meet, wait] = z.path
  expect([near(meet![1]! - meet![0]!), near(wait![1]), near(wait![1]! - wait![0]!)]).toEqual([20, near(meet![1]), 15])   // pause, flat, resume
  expect([z.waits, near(z.meets), z.out != null && z.out > 80 - 1e-9]).toEqual([false, near(meet![0]), true])   // at most 20 % ahead: not before 80 %
})

test('no gap: it rides the pause line to 100 %; the gate off: straight on; a wait that holds now starts it flat', () => {
  const s = { ...S, points: [[0, 0], [H, 2], [2 * H, 4], [24 * H, 25]] as [number, number][] }   // 2 % an hour
  expect(near(zigzag(s, { ...U, gate_gap: 0 })!.out)).toBe(80)                     // where the pause line reaches 100 %
  expect(near(zigzag(s, { ...U, gate_resume: false })!.out)).toBe(80)              // the resume line switched off: the same
  const off = zigzag(s, { ...U, gate_on: false })!
  expect([off.path.length, near(off.out)]).toEqual([2, near(24 * H + 75 / 2 * H)])  // 75 % to go at 2 % an hour
  const held = zigzag(s, { ...U, gate_held: true, gate_points: 12 })!              // 25 % used: over the resume line at 21.3 %
  expect([held.waits, held.path[1]![1], held.back]).toEqual([true, 25, held.path[1]])   // builds go on where its flat part ends
  const over = zigzag(s, { ...U, gate_resume: false, gate_points: 5 })!            // over the pause line at 19.3 %, no gap
  expect([over.waits, near(over.back![0]), over.back![1], near(over.out)])          // flat till it, on it to the last 12 h, then up
    .toEqual([true, 20, 25, near(156 * H + ((100 - 156 * H - 5) / 2) * H)])
  expect([zigzag(s, U)!.back, zigzag(s, { ...U, gate_gap: 0 })!.back]).toEqual([null, null])   // under the pause line: no wait
})

test("in the week's last 12 h it climbs straight on; none ends when it does not reach 100 % before the reset", () => {
  const late = zigzag({ ...S, points: [[0, 0], [H, 1], [2 * H, 2], [157 * H, 96]] }, U)!   // Sun 20:59, 1 % an hour: 100 % at 01:00
  expect([late.path.length, near(late.out)]).toEqual([2, near(161 * H)])
  expect(zigzag({ ...S, points: [[0, 0], [H, 0.1], [2 * H, 0.2], [160 * H, 16]] }, U)!.out).toBeNull()   // 0.1 % an hour: never
})

test('one turn: builds run from the resume line to the pause line at the usual pace, then wait while the calendar climbs the gap', () => {
  const s = { ...S, points: [[0, 0], [H, 2], [2 * H, 4], [24 * H, 25]] as [number, number][] }   // 2 % an hour, the gap 5
  const turn = turnOf(s, U)!
  expect([near(turn.run), near(turn.wait)]).toEqual([near(5 / (2 - 100 / 168)), near(5 / (100 / 168))])   // about 3.6 h, 8.4 h
  expect(turnOf({ ...s, points: [[0, 0], [H, 0.3], [2 * H, 0.6]] }, U)!.run).toBeNull()   // slower than the calendar: no pause
  expect([turnOf(s, { ...U, gate_gap: 0 }), turnOf(s, { ...U, gate_resume: false }), turnOf(s, { ...U, gate_on: false })]).toEqual([null, null, null])
})

test('the parts that ride the pause line, both ends on it: with no gap or the resume line off; never with a gap', () => {
  const s = { ...S, points: [[0, 0], [H, 2], [2 * H, 4], [24 * H, 25]] as [number, number][] }   // 2 % an hour
  const riding = (u: Usage) => {                                                  // each part of the path: on the line?
    const path = zigzag(s, u)!.path
    const parts = path.slice(1).map((b, i) => rides(pauseLine(s, u), path[i]!, b))
    return parts.filter((v, i) => i === 0 || v !== parts[i - 1])                 // runs of the same answer as one: it rides along the curve in many bits
  }
  expect([riding({ ...U, gate_resume: false }), riding({ ...U, gate_gap: 0 })]).toEqual([[false, true], [false, true]])   // up to it, then on it
  expect(riding({ ...U, gate_resume: false, gate_points: 5 })).toEqual([false, true, false])   // flat to it, on it, up in the last 12 h
  expect([riding(U).includes(true), zigzag(s, U)!.path.length > 3]).toEqual([false, true])   // a gap: up, flat, up, never on it
  expect(rides(null, [0, 20], [80, 100])).toBe(false)                              // the gate off: no line
})
