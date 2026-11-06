// A folder with no tests/run.sh (the Python tests are gone): a run of them passes with 0 tests, and tests/changed.py
// is skipped. Run by node's own test runner (devboard/check.sh runner).
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { pickWorld } from '../pickworld.mjs'
import { runTests } from '../world.mjs'
import { tempDir } from './tempdir.mjs'

test('runTests in a folder with no tests/run.sh: a pass with 0 tests, saying why', (it) => {
  const dir = tempDir(it, 'nopython')
  mkdirSync(dir, { recursive: true })
  const log = join(dir, 'suite.log')
  assert.equal(runTests(log, dir, []).status, 0)
  const text = readFileSync(log, 'utf8')
  assert.match(text, /^tests\/run\.sh is gone with the old Python app/)
  assert.match(text, /ALL CHECKS PASSED/)
})

test('covering in a folder with no tests/changed.py: no test covers a file', (it) => {
  const dir = tempDir(it, 'nopython')
  mkdirSync(dir, { recursive: true })
  assert.deepEqual(pickWorld(dir).covering(['dashboard/a.js']), [])
})
