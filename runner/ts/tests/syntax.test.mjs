// The parse check before a push (runner/ts/syntax.ts) on a made-up world: which files are read and by what, a removed
// file passed over, the log of what the parsers said, its queue.log line. The bash side: devboard/tests/
// test_shipping.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { parserOf, syntaxCheck } from '../syntax.ts'
import { shipKit } from './shipkit.mjs'

const SHA = 'abc1234def'

test('Python by its name or its first line, bash by its name, nothing else', () => {
  assert.equal(parserOf('runner/x.py', ''), 'python')
  assert.equal(parserOf('run-queue.sh', ''), 'bash')
  assert.equal(parserOf('bin/tool', '#!/usr/bin/env python3\nprint(1)\n'), 'python')
  assert.equal(parserOf('bin/other', '#!/bin/bash\n'), '')
  assert.equal(parserOf('README.md', 'python'), '')
})

test('each changed script read; one that does not parse named, the log keeps what the parsers said', () => {
  const w = shipKit()
  w.files[SHA] = { 'a.py': 'x = 1\n', 'b.sh': 'BROKEN (\n', 'README.md': 'BROKEN\n', 'gone.py': null,
    'bin/tool': '#!/usr/bin/python3\nBROKEN\n' }
  const check = syntaxCheck(w, SHA)
  assert.deepEqual(check, { bad: ['b.sh', 'bin/tool'], log: '/t/sessions/syntax-abc1234.log' })
  assert.deepEqual(w.steps, ['parse python a.py', 'parse bash b.sh', 'parse python bin/tool'])
  assert.equal(w.written['/t/sessions/syntax-abc1234.log'], 'b.sh: invalid syntax\nbin/tool: invalid syntax\n')
  assert.deepEqual(w.said, ['  abc1234 does not parse: b.sh bin/tool'])
})

test('all parse: said so, and its log written empty', () => {
  const w = shipKit()
  w.files[SHA] = { 'a.py': 'x = 1\n' }
  assert.deepEqual(syntaxCheck(w, SHA).bad, [])
  assert.equal(w.written['/t/sessions/syntax-abc1234.log'], '')
  assert.deepEqual(w.said, ['  abc1234 parses (the tests job tests its release)'])
})
