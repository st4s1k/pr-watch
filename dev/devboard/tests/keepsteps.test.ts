// The red "builds stop" line as a staircase (keepsteps.ts; the maintainer, 2026-10-27: "shouldn't it be a staircase?"):
// one step for each work day, up where that day ends (your usual end of day); share mode one flat step; none without a share.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { keepSteps, stepsIn } from '../hooks/keepsteps.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { SHIPPING } from './fixtures.ts'

const START = new Date(2026, 9, 26, 8, 0)                          // Monday 08:00, the week's start
const RESET = new Date(2026, 10, 2, 8, 0)                          // and its reset
const WEEK_MS = 7 * 24 * 3600 * 1000
const series: WeekSeries = { points: [[0, 0]], from: 0, opens: 93, days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], start: START.toISOString() }
const usage = (extra: Partial<Usage>): Usage => ({ ...SHIPPING.usage!, pace_line: { from: START.toISOString(), to: RESET.toISOString(),
  now: START.toISOString() }, ...extra })
const x = (day: number, hour: number) => ((new Date(2026, 9, 26 + day, hour).getTime() - START.getTime()) / WEEK_MS) * 100

test('auto (daily): one step for each work day, up at its end of day (18:00), 13.9 % a day', () => {
  const u = usage({ gate_mode: 'auto-daily', gate_auto_day: 13.9, gate_day_end: 18, gate_keep: 69.5 })
  const steps = keepSteps(series, u)!
  expect(steps.map((s) => Math.round(s.y * 10) / 10)).toEqual([30.5, 44.4, 58.3, 72.2, 86.1, 100])
  expect(steps.map((s) => s.to)).toEqual([x(0, 18), x(1, 18), x(2, 18), x(3, 18), x(4, 18), 100])
  expect(steps.map((s) => s.from)).toEqual([0, x(0, 18), x(1, 18), x(2, 18), x(3, 18), x(4, 18)])
})

test('work days: the same staircase with its own share; steps of equal height are one', () => {
  const u = usage({ gate_mode: 'workdays', gate_keep_day: 25, gate_day_end: 18, gate_keep: 100 })
  expect(keepSteps(series, u)!.map((s) => s.y)).toEqual([0, 25, 50, 75, 100])
  const first = keepSteps(series, u)![0]!
  expect([first.from, first.to]).toEqual([0, x(1, 18)])               // 5 days of 25 % are all 100 kept, until Tue 18:00
})

test('share is one flat step; whole keeps none; the Day view cuts the steps to its day', () => {
  expect(keepSteps(series, usage({ gate_mode: 'share', gate_keep: 20 }))).toEqual([{ from: 0, to: 100, y: 80 }])
  expect(keepSteps(series, usage({ gate_mode: 'whole' }))).toBeNull()
  const steps = keepSteps(series, usage({ gate_mode: 'auto-daily', gate_auto_day: 13.9, gate_day_end: 18, gate_keep: 69.5 }))!
  const cut = stepsIn(steps, x(1, 0), x(2, 0))!                       // Tuesday: its own step only
  expect(cut.map((s) => Math.round(s.y * 10) / 10)).toEqual([44.4, 58.3])
  expect([cut[0]!.from, cut[1]!.to]).toEqual([x(1, 0), x(2, 0)])
})
