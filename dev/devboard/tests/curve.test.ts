// The builds' curve and the pause curve (curve.ts, the twin of usage/curve.py; the maintainer, 2026-10-20: "starting slow
// ... and then gradually becoming parallel with the calendar line"): the same numbers as usage's test_usagecurve.py
// (curvecases.ts), the free moment and the search for a moment on a curve.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CASES as cases } from './curvecases.ts'
import { buildsY, firstX, freeMs, freeX, pauseY, shapeOf, softmax, softmin, type Shape } from '../hooks/curve.ts'

const sh: Shape = { start: cases.rule.start, under: cases.rule.under, pauseStart: cases.rule.pause_start, corner: cases.rule.corner,
  freeDay: cases.rule.free_day, freeHour: cases.rule.free_hour, points: cases.points }
const TO = new Date(2026, 9, 12, 8, 0).getTime()          // a Monday 08:00, this Mac's time: the week's end (no clock change in the week)
const x = (h: number) => (h / 168) * 100
const free = freeX(sh, TO)
const near = (got: number, want: number, digits = 6) => expect(Math.round(got * 10 ** digits)).toBe(Math.round(want * 10 ** digits))

test("the fixture's hours give the numbers the mockup's functions and usage.py give", () => {
  for (const c of cases.cases) {
    near(buildsY(sh, 0, x(c.h), free), c.builds, 6)
    near(pauseY(sh, 0, x(c.h)), c.pause, 6)
    near(pauseY(sh, 0, x(c.h), cases.drop), c.resume, 6)
  }
})

test('the builds start at 0 and the pause line at 0, both turn into the calendar a day on', () => {
  expect(buildsY(sh, 0, 0, free)).toBeLessThan(0.01)
  expect(pauseY(sh, 0, 0)).toBe(0)
  near(buildsY(sh, 0, x(48), free), x(48) - 5, 1)
  near(pauseY(sh, 0, x(48)), x(48) + 5, 1)
  near(pauseY(sh, 0, x(24)), x(24) + 5, 1)                                // a day on it is parallel
})

test('a corner of 0 is the plain max and min; big numbers do not overflow', () => {
  const sharp = { ...sh, corner: 0 }
  near(buildsY(sharp, 0, x(12), free), Math.max((5 / 24) * 12, x(12) - 5), 9)
  near(pauseY(sharp, 0, x(12)), Math.min(2 * x(12), x(12) + 5), 9)
  near(softmax(5000, 4000, 0.5), 5000)
  expect(softmin(1, 2, 0)).toBe(1)
})

test('the builds are free from the free hour (Fri 17:00 of this Mac) to the reset; a refill moves the start of it all', () => {
  expect(freeMs(sh, TO)).toBe(new Date(2026, 9, 9, 17, 0).getTime())
  near(free, x(105), 9)
  expect(buildsY(sh, 0, free - 0.01, free)).toBeLessThan(100)
  expect(buildsY(sh, 0, free, free)).toBe(100)
  expect(freeMs({ freeDay: 1, freeHour: 9 }, TO)).toBe(new Date(2026, 9, 5, 9, 0).getTime())   // the latest Monday 09:00
  expect(buildsY(sh, 50, 50, free)).toBeLessThan(0.01)                    // from 50 %: 0 there
  expect(shapeOf({ gate_points: 5 })).toMatchObject({ start: 5, under: 5, pauseStart: 2, corner: 1, freeDay: 5, freeHour: 17, points: 5 })
})

test('firstX finds the first x a test turns true, even when it turns false again after', () => {
  near(firstX((v) => v >= 3.5, 0, 10)!, 3.5, 6)
  near(firstX((v) => v >= 3.5 && v < 4, 0, 10)!, 3.5, 6)
  expect(firstX((v) => v >= 20, 0, 10)).toBeNull()
  expect(firstX((v) => v >= 0, 2, 10)).toBe(2)
})
