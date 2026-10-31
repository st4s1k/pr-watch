// Usage against the gate (run-queue.sh usage's line and its times, kept a minute or until gate.json changes; gate.json, 0 points
// when there is none; the pace line's start and end), the runners' pause
// (by you, by the health check, a stale health check saying nothing), the fetch of main at most once a minute, and
// Python's round.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { round } from '../hooks/reader/clock.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const LINE = '18 % of this 5 h window (resets 14:20) · 76 % of the week (resets Mon 12 08:00) · calendar 27 %, 49 points ahead, '
  + 'on pace again about Thu 14:20, no pause from Sun 20:00 (live, from Anthropic)'
const usagePy = (line = LINE) => (argv: string[]) => (argv[0] === TOOLS + '/run-queue.sh' && argv[1] === 'usage' ? 'last 5 h 1.0 M\n' + line + '\n' : '')

test("Python's round: an exact half to the even one, a near half as binary has it", () => {
  expect([round(2.5), round(3.5), round(0.125, 2), round(2.675, 2), round(1.015, 2), round(9.666, 2)]).toEqual([2, 4, 0.12, 2.67, 1.01, 9.67])
  expect([round(2.5000001), round(17.6250000001, 2)]).toEqual([3, 17.63])   // near a half is no half
})

