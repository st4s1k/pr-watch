// How many builders a lane has and who holds which item (runner/ts/builders.ts). Run by node's own test runner.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { buildersOf } from '../builders.ts'

test('the Refactor lane has two builders unless sessions.json says one; every other lane one; bad text gives the default', () => {
  assert.equal(buildersOf('', 'refactor'), 2)
  assert.equal(buildersOf('', 'bugs'), 1)
  assert.equal(buildersOf('{"refactor":{"builders":1}}', 'refactor'), 1)
  assert.equal(buildersOf('"x"', 'refactor'), 2)
  assert.equal(buildersOf('{"refactor":{"builders":"many"}}', 'refactor'), 2)
})
