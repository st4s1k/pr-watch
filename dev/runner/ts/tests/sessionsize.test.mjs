// The session size reminder (hooks/sessionsize.ts): none under 5 MB, one at 5 MB that names /handover (never /settle),
// then again only after 5 MB more. Run by node's own test runner (devboard/check.sh runner).
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { reminder } from '../../../hooks/sessionsize.ts'

test('no reminder at 4.9 MB', () => {
  assert.equal(reminder(4.9, undefined, 'topics'), null)
})

test('at 5 MB the reminder names /handover and not /settle', () => {
  const note = reminder(5, undefined, 'topics')
  assert.match(note, /\/handover/)
  assert.doesNotMatch(note, /\/settle/)
})

test('after a reminder at 5 MB none at 9.9 MB, one at 10 MB', () => {
  assert.equal(reminder(9.9, 5, 'topics'), null)
  assert.notEqual(reminder(10, 5, 'topics'), null)
})
