// The Mac's dark wake counted as sleep (runner/ts/darkwake.ts): pmset's line read, a look in dark wake adds its awake
// time (at most 5 min), an awake look adds none, a new start of the Mac starts at none; the tests job's reading
// (world.mjs macSlept) adds what the watchdog noted. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { darkIn, darkNext, darkNow, darkOf, darkText } from '../darkwake.ts'
import { clocksSlept, macSlept } from '../world.mjs'
import { tempDir } from './tempdir.mjs'

const AWAKE = 'Current System Capabilities are: CPU Graphics Audio Network\nCurrent Power State: 4\n'
const DARK = 'Current System Capabilities are: CPU Disk Network\nCurrent Power State: 4\n'

test('dark wake is a pmset line with no Graphics; an awake one, or no line, is not', () => {
  assert.equal(darkIn(DARK), true)
  assert.equal(darkIn(AWAKE), false)
  assert.equal(darkIn(''), false)                   // pmset failed: awake, as before
})

test('a look in dark wake adds its awake time; an awake look adds none; a long gap adds at most 5 min', () => {
  const old = { at: 1000, slept: 600, dark: 120 }
  assert.deepEqual(darkNext(old, 1060, 600, true), { at: 1060, slept: 600, dark: 180 })
  assert.deepEqual(darkNext(old, 1060, 600, false), { at: 1060, slept: 600, dark: 120 })
  assert.deepEqual(darkNext(old, 1100, 640, true), { at: 1100, slept: 640, dark: 180 })   // 40 s of it slept already
  assert.deepEqual(darkNext(old, 4600, 600, true), { at: 4600, slept: 600, dark: 420 })   // a doctor ran in that hour
  assert.deepEqual(darkNext(old, 990, 600, true), { at: 990, slept: 600, dark: 120 })     // the clock went back
  assert.deepEqual(darkNext(null, 1060, 600, true), { at: 1060, slept: 600, dark: 0 })    // the first look
})

test('a new start of the Mac starts at no dark wake; a reading a little lower is drift', () => {
  const old = { at: 1000, slept: 6000, dark: 900 }
  assert.deepEqual(darkNext(old, 1060, 100, true), { at: 1060, slept: 100, dark: 0 })
  assert.equal(darkNow(old, 100), 0)
  assert.deepEqual(darkNext(old, 1060, 5950, true), { at: 1060, slept: 6000, dark: 960 })
  assert.equal(darkNow(old, 5950), 900)
})

test("the note's text, read back; a bad line is none", () => {
  const d = { at: 1800000000, slept: 600, dark: 2880 }
  assert.equal(darkText(d), '1800000000 600 2880\n')
  assert.deepEqual(darkOf(darkText(d)), d)
  assert.equal(darkOf('x 1 2'), null)
  assert.equal(darkOf(''), null)
})

test("the tests job's sleep is the clocks' plus the dark wake the watchdog noted, of this start only", (it) => {
  const state = tempDir(it, 'darkwake')
  const clocks = clocksSlept()
  assert.ok(clocks !== null)
  assert.ok(Math.abs(macSlept(state) - clocks) <= 1)   // no note: the clocks alone
  writeFileSync(join(state, '.mac-dark'), darkText({ at: 1, slept: 0, dark: 500 }))
  assert.ok(Math.abs(macSlept(state) - clocks - 500) <= 1)
  writeFileSync(join(state, '.mac-dark'), darkText({ at: 1, slept: clocks + 3600, dark: 500 }))   // an older start's
  assert.ok(Math.abs(macSlept(state) - clocks) <= 1)
})
