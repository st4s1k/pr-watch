// The docs check before a push (runner/ts/docs.ts) on a made-up world: test_docs runs in the fix folder at the commit
// when README.md or docs/ changed, and only then; its queue.log line, its log when it fails, and no test at all when
// the fix folder could not be checked out. The real world:
// devboard/tests/test_shipdocs.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { docsCheck } from '../docs.ts'
import { shipKit } from './shipkit.mjs'

const SHA = 'abc1234def'

test('README.md or a file under docs/ changed: test_docs in the fix folder at the commit, its pass said', () => {
  for (const path of ['README.md', 'docs/using/README.md']) {
    const w = shipKit()
    w.files[SHA] = { [path]: 'a line\n', 'a.py': 'x = 1\n' }
    assert.equal(docsCheck(w, SHA), '')
    assert.deepEqual(w.steps, [`fix tree ${SHA}`, `test_docs at ${SHA}`])
    assert.deepEqual(w.said, ['  abc1234 passes test_docs'])
  }
})

test('test_docs fails: said, and its log is the answer', () => {
  const w = shipKit()
  w.files[SHA] = { 'README.md': 'TOO LONG\n' }
  assert.equal(docsCheck(w, SHA), '/t/sessions/docs-abc1234.log')
  assert.deepEqual(w.said, ['  abc1234 fails test_docs'])
})

test('no doc changed: nothing runs, nothing said; a README elsewhere or a docs word in a path is no doc', () => {
  const w = shipKit()
  w.files[SHA] = { 'a.py': 'x = 1\n', 'tests/README.md': 'TOO LONG\n', 'bin/docs/x.md': 'TOO LONG\n',
    'README.md.orig': 'TOO LONG\n' }
  assert.equal(docsCheck(w, SHA), '')
  assert.deepEqual(w.steps, [])
  assert.deepEqual(w.said, [])
})

test('the fix folder could not be put at the commit: no test_docs, the stop said, null', () => {
  const w = shipKit()
  w.files[SHA] = { 'README.md': 'a line\n' }
  w.noTree = true
  assert.equal(docsCheck(w, SHA), null)
  assert.deepEqual(w.steps, [`fix tree ${SHA}`])
  assert.deepEqual(w.said, ['  the fix folder could not be put at abc1234 for test_docs: stopping'])
})
