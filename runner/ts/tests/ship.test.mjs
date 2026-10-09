// A built item shipped (runner/ts/ship.ts) on a made-up world: the parse check, then the push and the release; one
// fix session in the fix folder when it does not parse, its sha checked again; still failing, or a fix session that
// did not finish: parked (stopping when the park cannot); the usage limit: the check again once it resets, never
// parked; the check timed out twice on a file: stopping, with no fix session.
// The bash side: devboard/tests/test_shipping.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fixPrompt, ship } from '../ship.ts'
import { shipKit } from './shipkit.mjs'

const BUILT = 'built00aaa'
const FIXED = 'fixed00bbb'

function world(built = { 'a.py': 'x = 1\n' }, fixed = { 'a.py': 'x = 1\n' }) {
  const w = shipKit()
  w.files[BUILT] = built
  w.files[FIXED] = fixed
  return w
}

test('it parses: pushed and released under the ship lock, no session', async () => {
  const w = world()
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.steps, ['parse python a.py', 'hold', 'fetch', `push ${BUILT}`, `shipped ${BUILT}`, 'fetch',
    'cut v1.3.0 at main0', 'let go'])
})

test('it does not parse: one fix session in the fix folder, its sha checked again and shipped', async () => {
  const w = world({ 'a.py': 'BROKEN\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.steps.slice(0, 5), ['parse python a.py', `fix tree ${BUILT}`, 'session fix', 'parse python a.py',
    'hold'])
  assert.ok(w.steps.includes(`push ${FIXED}`))
  assert.equal(w.tasks[0], fixPrompt(BUILT, '/t/sessions/syntax-built00.log', 'pr-watch-fix', 'pr-watch-dev'))
})

test('the parse check timed out twice on a file: stopping, that file named, no fix session, no push', async () => {
  const w = world({ 'big.py': 'x = 1\n' })
  w.slow['big.py'] = 2
  assert.equal(await ship(w, BUILT), 'stopping')
  assert.deepEqual(w.steps, ['parse python big.py', 'parse python big.py'])
  assert.deepEqual(w.said, ['  the parse check timed out on big.py: checking it once more',
    '  the parse check timed out on big.py: stopping'])
})

test('still failing after the fix session: parked, its files named (3 at most); nothing pushed', async () => {
  const broken = { 'a.py': 'BROKEN', 'b.py': 'BROKEN', 'c.sh': 'BROKEN', 'd.sh': 'BROKEN' }
  const w = world({ 'a.py': 'BROKEN\n' }, broken)
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.ok(w.steps.includes(`park.py First item. What it does. · it still does not parse after a fix session (a.py ` +
    `b.py c.sh; log /t/sessions/syntax-fixed00.log) · fixed00`))
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
})

test('still failing: parked by the title its build started with, when it has one', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'BROKEN\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT, 'Old title.'), 'parked')
  assert.ok(w.steps.some((s) => s.startsWith('park.py Old title. · it still does not parse')))
})

test('still failing and the park could not: stopping, said', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'BROKEN\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  w.parked = false
  assert.equal(await ship(w, BUILT), 'stopping')
  assert.equal(w.said.at(-1), '  still failing after a fix session: stopping')
})

test('a fix session that did not finish: parked with its result line, or that there was none', async () => {
  for (const [result, said] of [['FAILED fix · no idea', 'FAILED fix · no idea'], ['', 'no result line']]) {
    const w = world({ 'a.py': 'BROKEN\n' })
    w.sessions = [{ result }]
    assert.equal(await ship(w, BUILT), 'parked')
    assert.ok(w.steps.includes(`park.py First item. What it does. · the fix session did not finish (${said}); log ` +
      '/t/sessions/syntax-built00.log · built00'))
  }
})

test('the usage limit stopped the fix session: the check again once it resets, with a fix session of its own', async () => {
  const w = world({ 'a.py': 'BROKEN\n' })
  const limitWait = { seconds: 1500, again: 'again at 20:51 (the limit resets 20:50)' }
  w.sessions = [{ limited: true, limitWait }, { result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.slept, [1500])
  assert.equal(w.steps.filter((s) => s === 'session fix').length, 2)
  assert.ok(w.said.includes('  the usage limit stopped the fix session: the check again at 20:51 (the limit resets 20:50)'))
})

test('the push could not: stopping', async () => {
  const w = world()
  w.moved = true
  w.rebases = [false, false]
  assert.equal(await ship(w, BUILT), 'stopping')
})

test("the fix session's task names its folder, the build folder and its one last line", () => {
  const task = fixPrompt('abc', '/t/x.log', 'pr-watch-bugfix', 'pr-watch-bugs')
  assert.match(task, /^Scripts of commit abc do not parse \(log: \/t\/x\.log\)\. /)
  assert.match(task, /The commit is checked out in \.\.\/pr-watch-bugfix: fix the syntax there/)
  assert.match(task, /Do not touch \.\.\/pr-watch-bugs: the next item is being built in it, /)
  assert.match(task, /End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>\.$/)
})
