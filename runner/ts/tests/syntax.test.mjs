// The parse check before a push (runner/ts/syntax.ts) on a made-up world: which files are read and by what, a removed
// file passed over, the log of what the parsers said, its queue.log line, a parser that timed out tried once more and
// a second timeout ending the check. The real parsers: parsefile.test.mjs; the bash side: devboard/tests/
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
  assert.deepEqual(check, { bad: ['b.sh', 'bin/tool'], log: '/t/sessions/syntax-abc1234.log', timedOut: '' })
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

test('a parser that timed out: that file checked once more, its second answer kept', () => {
  const w = shipKit()
  w.files[SHA] = { 'a.py': 'x = 1\n', 'b.sh': 'BROKEN (\n' }
  w.slow['a.py'] = 1
  assert.deepEqual(syntaxCheck(w, SHA), { bad: ['b.sh'], log: '/t/sessions/syntax-abc1234.log', timedOut: '' })
  assert.deepEqual(w.steps, ['parse python a.py', 'parse python a.py', 'parse bash b.sh'])
  assert.deepEqual(w.said, ['  the parse check timed out on a.py: checking it once more',
    '  abc1234 does not parse: b.sh'])
})

test('timed out twice: the check ends on that file, no answer said, the files after it not read', () => {
  const w = shipKit()
  w.files[SHA] = { 'a.sh': 'BROKEN (\n', 'big.py': 'x = 1\n', 'c.py': 'x = 1\n' }
  w.slow['big.py'] = 2
  assert.deepEqual(syntaxCheck(w, SHA), { bad: ['a.sh'], log: '/t/sessions/syntax-abc1234.log', timedOut: 'big.py' })
  assert.deepEqual(w.steps, ['parse bash a.sh', 'parse python big.py', 'parse python big.py'])
  assert.equal(w.written['/t/sessions/syntax-abc1234.log'], 'a.sh: invalid syntax\n')
  assert.deepEqual(w.said, ['  the parse check timed out on big.py: checking it once more'])
})
