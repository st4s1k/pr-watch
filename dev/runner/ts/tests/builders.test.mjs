// How many builders a lane has and who holds which item (runner/ts/builders.ts). Run by node's own test runner.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { buildersOf, takenBy } from '../builders.ts'

test('the Refactor lane has two builders unless sessions.json says one; every other lane one; bad text gives the default', () => {
  assert.equal(buildersOf('', 'refactor'), 2)
  assert.equal(buildersOf('', 'bugs'), 1)
  assert.equal(buildersOf('{"refactor":{"builders":1}}', 'refactor'), 1)
  assert.equal(buildersOf('"x"', 'refactor'), 2)
  assert.equal(buildersOf('{"refactor":{"builders":"many"}}', 'refactor'), 2)
})

test("an item the other builder holds is taken; your own is not; a pair is taken when one of its pieces is held", () => {
  const record = { 1: ['A', 'B · C'], 2: ['D'] }
  assert.equal(takenBy(record, '2', 'A'), true)
  assert.equal(takenBy(record, '2', 'D'), false)
  assert.equal(takenBy(record, '2', 'C'), true)
  assert.equal(takenBy(record, '1', 'A · D'), true)
  assert.equal(takenBy(record, '1', 'E'), false)
  assert.equal(takenBy({}, '1', 'A'), false)
})
