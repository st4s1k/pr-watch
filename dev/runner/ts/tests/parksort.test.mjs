// The parked items sorted once (runner/ts/parksort.ts): which steps are due, the one line told. Run:
//   node --no-warnings --test runner/ts/tests/parksort.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { SORT, sortLine, stepsDue } from '../parksort.ts'

const step = (lane, id, how) => ({ lane, id, do: how, why: 'because' })
const at = (lane, id, waits = []) => ({ lane, id, waits })

test('stepsDue keeps only the steps whose item is parked in the step\'s lane', () => {
  const steps = [step('tools', 'a', 'later'), step('app', 'a', 'remove'), step('tools', 'b', 'unpark')]
  const got = stepsDue(steps, [at('tools', 'a'), at('tools', 'c')])
  assert.deepEqual(got.map((s) => `${s.lane}/${s.id}`), ['tools/a'])
})

test('a waits step is skipped when the item has waits already', () => {
  const steps = [step('tools', 'a', 'waits'), step('tools', 'b', 'waits'), step('tools', 'c', 'later')]
  const got = stepsDue(steps, [at('tools', 'a', ['maintenance mode']), at('tools', 'b'), at('tools', 'c', ['x'])])
  assert.deepEqual(got.map((s) => s.id), ['b', 'c'])
})

test('sortLine counts each kind that moved and gives nothing for none', () => {
  const went = [...Array(9)].map((_, i) => step('tools', `w${i}`, 'waits')).concat(
    step('tools', 'l1', 'later'), step('tools', 'l2', 'later'),
    ...[...Array(6)].map((_, i) => step('bugs', `r${i}`, 'remove')), step('tools', 'u', 'unpark'))
  assert.equal(sortLine(went), 'Parked items sorted once: 9 got a Waits line, 2 to later, 6 deleted, 1 back in its queue')
  assert.equal(sortLine([step('tools', 'l1', 'later')]), 'Parked items sorted once: 1 to later')
  assert.equal(sortLine([]), '')
})

test('SORT has 18 rows and no item twice', () => {
  assert.equal(SORT.length, 18)
  assert.equal(new Set(SORT.map((s) => `${s.lane}/${s.id}`)).size, SORT.length)
  assert.ok(SORT.every((s) => s.why.length > 0))
})
