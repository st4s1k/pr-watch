// One script parsed for the parse check (runner/ts/parsefile.mjs), with the real parsers: a 700 KB Python file and
// shell script parse, a broken one fails and its error names the item's path, a parser that sleeps past the timeout
// is killed at it, the temp files gone each time; the check's git reads (world.mjs's gitWithin) end at their timeout
// too. The check around it: syntax.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { parseFile } from '../parsefile.mjs'
import { gitWithin } from '../world.mjs'

const home = mkdtempSync(join(tmpdir(), 'parsefile.'))
const temp = join(home, 'tmp')                      // parseFile's temp files go here: empty after each call
mkdirSync(temp)
process.env.TMPDIR = temp
after(() => rmSync(home, { recursive: true, force: true }))

const big = (line) => line.repeat(Math.ceil(700 * 1024 / line.length))

// <run>() with a fake <name> first on PATH that sleeps 30 s; how long it took, in ms
function sleepy(name, run) {
  const bin = join(home, `bin-${name}`)
  mkdirSync(bin)
  writeFileSync(join(bin, name), '#!/bin/sh\nexec sleep 30\n')
  chmodSync(join(bin, name), 0o755)
  const path = process.env.PATH
  process.env.PATH = `${bin}:${path}`
  const started = Date.now()
  try {
    run()
  } finally {
    process.env.PATH = path
  }
  return Date.now() - started
}

test('a 700 KB Python file and a 700 KB shell script parse', () => {
  const started = Date.now()
  assert.deepEqual(parseFile('python', 'tests/test_pages.py', big('x = "some words here"\n')),
    { ok: true, said: '', timedOut: false })
  assert.deepEqual(parseFile('bash', 'run-queue.sh', big('echo "some words here"\n')),
    { ok: true, said: '', timedOut: false })
  assert.ok(Date.now() - started < 30000)
  assert.deepEqual(readdirSync(temp), [])
})

test('a broken script does not parse, and what its parser said names the item\'s path, not the temp file', () => {
  const py = parseFile('python', 'runner/bad.py', 'def (\n')
  assert.equal(py.ok, false)
  assert.equal(py.timedOut, false)
  assert.match(py.said, /File "runner\/bad\.py", line 1/)
  assert.match(py.said, /SyntaxError/)
  const sh = parseFile('bash', 'runner/bad.sh', 'if then (\n')
  assert.equal(sh.ok, false)
  assert.match(sh.said, /^runner\/bad\.sh: line 1: syntax error/)
  assert.doesNotMatch(py.said + sh.said, /pr-watch-parse/)
  assert.deepEqual(readdirSync(temp), [])
})

test('a parser that sleeps past the timeout is killed at it: timed out, not a syntax error', () => {
  const took = sleepy('bash', () => assert.deepEqual(parseFile('bash', 'run-queue.sh', 'echo hi\n', 1),
    { ok: false, said: '', timedOut: true }))
  assert.ok(took < 10000)
  assert.deepEqual(readdirSync(temp), [])
})

test('a git read of the check that sleeps past its timeout is killed at it, with an error saying so', () => {
  const took = sleepy('git', () => assert.throws(() => gitWithin(1, home, 'show', 'abc:big.py'),
    { message: 'git show abc:big.py timed out after 1 s' }))
  assert.ok(took < 10000)
})
