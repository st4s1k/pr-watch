// A feature ships fully covered by its own tests (runner/ts/covered.ts, ship.ts) on a made-up world: the feature runner's
// (lane '') commit that changes code needs a changed test file, each changed Python line run by the changed tests, each
// changed dashboard/ui component named by one; a bug commit is not checked; a failing commit gets a fix session and
// ships once covered. The real measuring: coverworld.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { coveredCheck, moduleOf } from '../covered.ts'
import { fixPrompt, ship, uncovered } from '../ship.ts'
import { shipKit } from './shipkit.mjs'

const BUILT = 'built00aaa'
const FIXED = 'fixed00bbb'
const CODE = { 'bin/x/api.py': 'x = 1\n' }
const TEST = { 'bin/x/tests/test_api.py': 'import api\n' }

// The feature runner's world; <left>: the lines the tests leave unrun at each sha, "path:lines" each
function world(files, left = {}, lane = '') {
  const w = shipKit()
  w.lane = lane
  Object.assign(w.files, { [BUILT]: files, [FIXED]: { ...files, ...TEST } })
  w.coverLog = (sha) => `/t/sessions/cover-${sha.slice(0, 7)}.log`
  w.untested = (paths, tests, log) => {
    w.steps.push(`untested ${paths.join(' ')} by ${tests.join(' ')} · ${log}`)
    return left[w.at['/w/pr-watch-work/fix']] ?? []
  }
  return w
}

test('a test file is a module the way tests/run.sh names it', () => {
  assert.equal(moduleOf('tests/test_server.py'), 'test_server')
  assert.equal(moduleOf('bin/errors/tests/test_plugin.py'), 'errors.tests.test_plugin')
})

test('code changed and no test file: refused, said', () => {
  const w = world(CODE)
  assert.deepEqual(coveredCheck(w, BUILT), { missing: ['no test file changed or added'], log: '' })
  assert.deepEqual(w.said, ['  built00 changes code and no test file'])
  assert.deepEqual(w.steps, [])
})

test('a test file the commit removed is no test', () => {
  const w = world({ ...CODE, 'bin/x/tests/test_api.py': null })
  assert.deepEqual(coveredCheck(w, BUILT).missing, ['no test file changed or added'])
})

test('an untested changed Python line: listed with its log, in the fix folder, by the changed tests only', () => {
  const w = world({ ...CODE, ...TEST }, { [BUILT]: ['bin/x/api.py:1'] })
  assert.deepEqual(coveredCheck(w, BUILT), { missing: ['bin/x/api.py:1'], log: '/t/sessions/cover-built00.log' })
  assert.deepEqual(w.steps, [`fix tree ${BUILT}`, 'untested bin/x/api.py by x.tests.test_api · /t/sessions/cover-built00.log'])
  assert.deepEqual(w.said, ['  built00 is not covered by its own tests: bin/x/api.py:1'])
})

test('every changed line run: covered, said', () => {
  const w = world({ ...CODE, ...TEST })
  assert.deepEqual(coveredCheck(w, BUILT), { missing: [], log: '' })
  assert.deepEqual(w.said, ['  built00 is covered by its own tests'])
})

test('a changed dashboard/ui component needs a changed test that names its file', () => {
  const w = world({ 'dashboard/ui/prrow/prrow.js': 'x\n', 'tests/test_pages.py': 'prrow.js is drawn\n' })
  assert.deepEqual(coveredCheck(w, BUILT).missing, [])
  w.files[BUILT]['tests/test_pages.py'] = 'nothing here\n'
  assert.deepEqual(coveredCheck(w, BUILT).missing, ['dashboard/ui/prrow/prrow.js (no changed test names it)'])
  assert.ok(!w.steps.some((s) => s.startsWith('untested')))   // no Python changed: nothing measured
})

test('no code changed (a doc, a note, a test alone): nothing checked, nothing said', () => {
  const w = world({ 'README.md': 'x\n', 'WORK.md': 'y\n', ...TEST })
  assert.deepEqual(coveredCheck(w, BUILT), { missing: [], log: '' })
  assert.deepEqual(w.said, [])
})

test('the bug, tests and tools runners are not checked; a world that cannot measure checks nothing', () => {
  for (const lane of ['bugs', 'testfix', 'tools']) assert.deepEqual(coveredCheck(world(CODE, {}, lane), BUILT).missing, [])
  const w = world(CODE)
  delete w.untested
  assert.deepEqual(coveredCheck(w, BUILT).missing, [])
})

test('the fix folder cannot be put at the commit: null, said; the measuring failed: said, not held against it', () => {
  const w = world({ ...CODE, ...TEST })
  w.noTree = true
  assert.equal(coveredCheck(w, BUILT), null)
  assert.deepEqual(w.said, ['  the fix folder could not be put at built00 for the coverage check: stopping'])
  const v = world({ ...CODE, ...TEST })
  v.untested = () => null
  assert.deepEqual(coveredCheck(v, BUILT).missing, [])
  assert.deepEqual(v.said, ['  the coverage of built00 could not be measured: not held against it'])
})

test('ship, feature lane: no test file goes to a fix session; its sha, covered, ships', async () => {
  const w = world(CODE)
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.equal(w.tasks[0], fixPrompt(uncovered(BUILT, ['no test file changed or added'], ''), '../pr-watch-work/fix',
    '../pr-watch-work/dev'))
  assert.ok(w.steps.includes(`push ${FIXED}`))
  assert.ok(!w.steps.includes(`push ${BUILT}`))
})

test('ship, feature lane: an untested line goes to a fix session, with the list; covered after it, shipped', async () => {
  const w = world({ ...CODE, ...TEST }, { [BUILT]: ['bin/x/api.py:1,4-6'] })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.equal(w.tasks[0], fixPrompt(uncovered(BUILT, ['bin/x/api.py:1,4-6'], '/t/sessions/cover-built00.log'),
    '../pr-watch-work/fix', '../pr-watch-work/dev'))
  assert.match(w.tasks[0], /bin\/x\/api\.py:1,4-6/)
  assert.match(w.tasks[0], /fail without the change/)
  assert.ok(w.steps.includes(`push ${FIXED}`))
})

test('ship, feature lane: still untested after the fix session: parked with the list, nothing pushed', async () => {
  const w = world({ ...CODE, ...TEST }, { [BUILT]: ['bin/x/api.py:1'], [FIXED]: ['bin/x/api.py:1'] })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.ok(w.steps.some((s) => s.startsWith('park.py First item. What it does. · its tests still leave code untested ' +
    'after a fix session (bin/x/api.py:1; log /t/sessions/cover-fixed00.log)')))
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
})

test('ship, bug lane: the same commit is not checked, no session, pushed', async () => {
  const w = world(CODE, {}, 'bugs')
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.tasks, [])
  assert.ok(w.steps.includes(`push ${BUILT}`))
})

test('a file the commit removed has nothing to cover; chat.js is not named by sidechat.js', () => {
  const w = world({ 'dashboard/ui/x/x.js': null, 'bin/x/old.py': null, 'tests/test_pages.py': 'y\n' })
  assert.deepEqual(coveredCheck(w, BUILT), { missing: [], log: '' })
  const v = world({ 'dashboard/ui/chat/chat.js': 'x\n', 'tests/test_pages.py': 'sidechat.js is drawn\n' })
  assert.deepEqual(v.files[BUILT]['dashboard/ui/chat/chat.js'], 'x\n')
  assert.deepEqual(coveredCheck(v, BUILT).missing, ['dashboard/ui/chat/chat.js (no changed test names it)'])
  v.files[BUILT]['tests/test_pages.py'] = 'ui/chat/chat.js is drawn\n'
  assert.deepEqual(coveredCheck(v, BUILT).missing, [])
})
