// The builds' curve and the pause curve (usage/curve.ts; the maintainer, 2026-10-20: "starting slow ... and then
// gradually becoming parallel with the calendar line", "for the pause line the same, it's impossible for it to jump to
// pause line first instant of the first day", "from Fri 17:00 (configurable) all the usage can be taken by build"). The
// same numbers as the board's tests (devboard/tests/curvecases.ts).
//   node --test runner/ts/tests/usagecurve.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { CASES } from '../../../devboard/tests/curvecases.ts'
import * as budget from '../../../usage/budget.ts'
import * as curve from '../../../usage/curve.ts'
import { DAY, HOUR, local } from './usagekit.mjs'

const START = local(2026, 10, 5, 8, 0)                                    // a Monday, this Mac's time (no clock change in its week)
const RESET = START + 7 * DAY
const RULE = CASES.rule
const at = (hours) => START + hours * HOUR
const cal = (hours) => (100 * hours) / 168
const builds = (hours, rule = RULE) => budget.lineAt(budget.lineMaker('auto', rule, [], START, RESET)(at(hours)), at(hours))
const pause = (hours, drop = 0.0, rule = RULE, points = 5.0) => budget.pauseAt(cal(hours), points, drop, rule)
const near = (a, b, delta) => assert.ok(Math.abs(a - b) <= delta, `${a} is not within ${delta} of ${b}`)

test('the fixture gives the same numbers as the board', () => {
  for (const c of CASES.cases) {
    near(builds(c.h), c.builds, 5e-7)
    near(pause(c.h), c.pause, 5e-7)
    near(pause(c.h, CASES.drop), c.resume, 5e-7)
  }
})

test("the builds' line starts at 0, climbs at the start and meets the calendar under the gap", () => {
  near(builds(0), 0, 0.01)
  near(((builds(0.5) - builds(0.25)) / 0.25) * 24, 5, 0.5)                // % a day, near the start
  near(builds(24), cal(24) - 5, 0.1)                                      // a day on it is parallel
  near(builds(48), cal(48) - 5, 0.1)
})

test('the pause line starts at 0 and is the calendar plus the points by a day', () => {
  assert.equal(pause(0), 0)
  near(pause(48), cal(48) + 5, 0.1)
  near(pause(24), cal(24) + 5, 0.1)
})

test('a corner of 0 is the plain max and min', () => {
  const sharp = { ...RULE, corner: 0 }
  assert.equal(builds(12, sharp), Math.max((5 / 24) * 12, cal(12) - 5))
  assert.equal(pause(12, 0.0, sharp), Math.min(2 * cal(12), cal(12) + 5))
})

test('a corner is kept from 0 to 1, a larger one reads as 1', () => {
  assert.equal(budget.number({ corner: 99 }, 'corner'), 1.0)
  assert.equal(budget.number({ corner: 0.4 }, 'corner'), 0.4)
  assert.equal(budget.number({}, 'corner'), 1.0)
})

test('the builds have no limit from the free hour to the reset', () => {
  assert.equal(curve.freeFrom(5, 17, RESET), at(105))
  assert.ok(builds(104.99) < 100)
  assert.equal(builds(105), 100)
  assert.equal(builds(167), 100)
  assert.equal(curve.freeFrom(1, 9, RESET), at(1))                        // the latest Monday 09:00 before the reset
})

test('softmax is safe with big numbers', () => {
  assert.ok(Number.isFinite(curve.softmax(5000, 4000, 0.5)))
  near(curve.softmax(5000, 4000, 0.5), 5000, 1e-7)
  assert.equal(curve.softmin(1, 2, 0), 1)
})

test('first finds the moment a rising test turns true, to a hundredth of a second', () => {
  const found = curve.first((t) => t >= START + 3.5e6, START, START + 10e6)
  near(found - START, 3.5e6, 0.01e6)
  assert.equal(curve.first(() => false, START, START + 10e6), null)
})

test('reaches is the moment the curve gets there, or none', () => {
  const line = budget.lineMaker('auto', RULE, [], START, RESET)(at(0))
  const found = budget.reaches(line, 20.0)
  near(budget.lineAt(line, found), 20.0, 0.01)
  assert.equal(budget.reaches(line, 100.0), at(105))                      // the free hour: the line is 100 there
})
