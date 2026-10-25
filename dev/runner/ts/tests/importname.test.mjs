// An item's test named the old way is retried under the name that imports (runner/ts/testbatch.ts)
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { inTestsFolder, unimported } from '../testbatch.ts'

test('a module the run could not import is found in the log', () => {
  const lines = ["ModuleNotFoundError: No module named 'tickets.test_api'", "No module named 'tickets.test_api'"]
  assert.deepEqual(unimported(lines), ['tickets.test_api'])
})

test('a test of that module is retried as <plugin>.tests.<module>; others are not', () => {
  const missing = ['tickets.test_api']
  assert.equal(inTestsFolder('tickets.test_api.Routes.test_get', missing), 'tickets.tests.test_api.Routes.test_get')
  assert.equal(inTestsFolder('tickets.test_api', missing), 'tickets.tests.test_api')
  assert.equal(inTestsFolder('test_other.A.b', missing), null)
})
