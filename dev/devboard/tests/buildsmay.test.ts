// "Builds may use …" (components/BuildsMay.tsx; the maintainer, 2026-10-15: "maybe a dropdown with usage modes ... put
// them together somehow beautifully", then "yes" to mockups/usage-onemode C): the one row and its eight choices, the menu
// with what each does now, a pick written to gate.json with every number kept, each choice's box writing its own number,
// the work days' now-line, the gap never over the pause points, gate.json and the board's value one for the other, and
// the red line where builds stop.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { gateJson, gateNow, gateOf, keepLine, withGate } from '../hooks/gate.ts'
import type { GateMode, Usage, WeekSeries } from '../hooks/model.ts'
import { dayStart, modeOf, workdayNames, workdaysLeft } from '../hooks/reader/gatemode.ts'
import { CHOICE_LINE, CHOICES } from './fixtures.ts'
const [WHOLE, WORKDAYS, SHARE, CALENDAR, , RATE, DAILY, AUTO] = CHOICES
const NUMBERS = { budget: 40, keep: 20, keep_day: 8, rate: 5, start: 5, under: 5, pause_start: 2, corner: 1, free_day: 5, free_hour: 17 }                  // every choice's number, as the fixtures keep them
const json = (mode: GateMode) => JSON.stringify({ mode, points: 40, ...NUMBERS })
test('the work days: today and each work day before the reset date; the day starts at the reset hour', () => {
  const reset = new Date(2026, 9, 19, 8, 0)                                  // a Monday
  const left = (...now: number[]) => workdaysLeft(new Date(2026, 9, now[0]!, now[1]!), reset)
  expect([left(15, 17), left(16, 17), left(17, 9), left(18, 9), left(19, 7)]).toEqual([2, 1, 0, 0, 0])
  expect(workdaysLeft(new Date(2026, 9, 19, 9), new Date(2026, 9, 26, 8))).toBe(5)
  expect(workdayNames(new Date(2026, 9, 15, 17), reset)).toBe('Thu, Fri')
  const week = new Date(2026, 10, 2, 8)                                      // the next Monday: Tue 27 Oct is in its week
  const tue = (hour: number) => new Date(2026, 9, 27, hour)
  expect([workdaysLeft(tue(17), week, 18), workdaysLeft(tue(22), week, 18)]).toEqual([4, 3])   // today counts until its end hour
  const at = (s: number) => workdaysLeft(new Date(2026, 9, 27, 17, 31, s), week, 17.5225)   // an end hour that is not whole minutes
  expect([at(20), at(21)]).toEqual([4, 3])
  expect(workdayNames(tue(22), week, 18)).toBe('Wed, Thu, Fri')
  expect(dayStart(new Date(2026, 9, 21, 17, 30), new Date(2026, 9, 26, 8, 0))).toEqual(new Date(2026, 9, 21, 8, 0))
  expect(dayStart(new Date(2026, 9, 21, 7, 30), new Date(2026, 9, 26, 8, 0))).toEqual(new Date(2026, 9, 20, 8, 0))
  expect([modeOf({ budget: 40 }), modeOf({ points: 5 }), modeOf({ on: false, keep: 20 }), modeOf({ on: false }), modeOf({ mode: 'rate', on: false })])
    .toEqual(['budget', 'calendar', 'share', 'whole', 'rate'])
})

test("gate.json and the board's value one for the other: every choice, every number", () => {
  for (const d of CHOICES) {
    const u = d.usage!
    const value = gateNow(u)
    expect(JSON.parse(gateJson(value))).toEqual({ mode: u.gate_mode, points: 40, ...NUMBERS })
    expect(gateNow(withGate(d, { ...value, keep: 33, rate: 7 })!.usage)).toEqual({ ...value, keep: 33, rate: 7 })
  }
  expect(gateJson({ ...gateNow(WHOLE!.usage), gap: 8 })).toBe(JSON.stringify({ mode: 'whole', points: 40, gap: 8, ...NUMBERS }))
  expect(JSON.parse(gateJson(gateNow({ ...CALENDAR!.usage!, gate_resume: false })))).not.toHaveProperty('resume')   // the box has no switch for it: a write puts it back on
  expect(withGate(CALENDAR!, gateNow({ ...CALENDAR!.usage!, gate_resume: false }))!.usage!.gate_resume).toBe(true)
})
