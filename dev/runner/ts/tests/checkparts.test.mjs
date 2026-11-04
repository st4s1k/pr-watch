// The check's rerun of a failed part (runner/ts/checkparts.mjs): made-up runs in a temp folder.
// Run by node's own test runner (devboard/check.sh runner).
import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, rmSync, writeFileSync, appendFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { failedParts, runWithRerun } from '../checkparts.mjs'

// A run whose results come from <results> (an exit status per run); it prints what check.sh prints
function world(results, failing = 'tests runner') {
  const dir = mkdtempSync(join(tmpdir(), 'checkparts-'))
  const w = { dir, log: join(dir, 'check.log'), runs: [], flakes: [] }
  w.run = (parts, to, flag) => {
    const status = results.shift() ?? 0
    w.runs.push(parts.join(' '))
    ;(flag === 'a' ? appendFileSync : writeFileSync)(to, status ? `FAILED: ${failing}\n` : 'ALL BOARD CHECKS PASSED\n')
    return status
  }
  w.go = (parts) => runWithRerun(w.run, parts, w.log, 'w', (p) => w.flakes.push(p.join(' ')))
  return w
}

test('a part that passes the first time runs once', () => {
  const w = world([0])
  assert.equal(w.go(['tests', 'runner']), true)
  assert.deepEqual(w.runs, ['tests runner'])
  rmSync(w.dir, { recursive: true })
})

test('a part that fails then passes: the check passes and the part is named', () => {
  const w = world([1, 0])
  assert.equal(w.go(['tests', 'types', 'runner']), true)
  assert.deepEqual(w.runs, ['tests types runner', 'tests runner'])
  assert.deepEqual(w.flakes, ['tests runner'])
  rmSync(w.dir, { recursive: true })
})

test('a part that fails twice is the old failure, and the first log keeps it', () => {
  const w = world([1, 1])
  assert.equal(w.go(['tests', 'runner']), false)
  assert.deepEqual(w.flakes, [])
  assert.match(readFileSync(w.log, 'utf8'), /FAILED: tests runner/)
  rmSync(w.dir, { recursive: true })
})

test('a failure that names no part is not rerun', () => {
  const w = world([1], 'tests-left-behind')
  assert.equal(w.go(['tests', 'runner']), false)
  assert.equal(w.runs.length, 1)
  assert.deepEqual(failedParts('FAILED: tests-left-behind'), [])
  rmSync(w.dir, { recursive: true })
})
