// A feature ships fully covered by its own tests (runner/ts/covered.ts, ship.ts) on a made-up world: the feature runner's
// (lane '') commit that changes a dashboard/ui component needs a changed Rust test file (crates/*/tests/ or
// dev/board-window/tests/) and a changed test that names the component; a bug commit with a page test is refused; a failing commit
// gets a fix session and ships once covered. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { coveredCheck, pageTests } from '../covered.ts'
import { fixPrompt, pageTested, ship, uncovered } from '../ship.ts'
import { shipKit } from './shipkit.mjs'

const BUILT = 'built00aaa'
const FIXED = 'fixed00bbb'
const CODE = { 'dashboard/ui/review/reviewcard.js': 'x\n' }
const TEST = { 'crates/prw/tests/testsuite/review_card_look.rs': '// reviewcard.js: one column\n' }

// The feature runner's world (lane ''); the fix commit adds the test
function world(files, lane = '') {
  const w = shipKit()
  w.lane = lane
  Object.assign(w.files, { [BUILT]: files, [FIXED]: { ...files, ...TEST } })
  return w
}

test('a commit changing a dashboard/ui file and the Rust test that names it passes (the real case)', () => {
  const w = world({ ...CODE, ...TEST })
  assert.deepEqual(coveredCheck(w, BUILT), { missing: [], log: '' })
  assert.deepEqual(w.said, ['  built00 is covered by its own tests'])
})

test('a test file is a Rust test under crates/*/tests/ (testsuite too) or dev/board-window/tests/, no other', () => {
  for (const path of ['crates/prw/tests/testsuite/x.rs', 'crates/core/tests/x.rs', 'dev/board-window/tests/x.rs']) {
    assert.deepEqual(coveredCheck(world({ ...CODE, [path]: 'reviewcard.js\n' }), BUILT).missing, [], path)
  }
  for (const path of ['tests/test_x.py', 'crates/prw/src/x.rs', 'crates/prw/tests/x.md', 'docs/tests/x.rs']) {
    assert.deepEqual(coveredCheck(world({ ...CODE, [path]: 'reviewcard.js\n' }), BUILT).missing,
      ['no test file changed or added'], path)
  }
})

test('code changed and no test file: refused, said', () => {
  const w = world(CODE)
  assert.deepEqual(coveredCheck(w, BUILT), { missing: ['no test file changed or added'], log: '' })
  assert.deepEqual(w.said, ['  built00 changes code and no test file'])
})

test('a test file the commit removed is no test', () => {
  const w = world({ ...CODE, 'crates/prw/tests/testsuite/review_card_look.rs': null })
  assert.deepEqual(coveredCheck(w, BUILT).missing, ['no test file changed or added'])
})

test('a changed dashboard/ui component needs a changed test that names its file', () => {
  const w = world({ ...CODE, ...TEST })
  w.files[BUILT]['crates/prw/tests/testsuite/review_card_look.rs'] = '// nothing here\n'
  assert.deepEqual(coveredCheck(w, BUILT).missing, ['dashboard/ui/review/reviewcard.js (no changed test names it)'])
  assert.deepEqual(w.said, ['  built00 is not covered by its own tests: dashboard/ui/review/reviewcard.js ' +
    '(no changed test names it)'])
})

test('no component changed (a doc, a note, a test alone): nothing checked, nothing said', () => {
  const w = world({ 'README.md': 'x\n', 'WORK.md': 'y\n', ...TEST })
  assert.deepEqual(coveredCheck(w, BUILT), { missing: [], log: '' })
  assert.deepEqual(w.said, [])
})

const PAGE = 'crates/prw/tests/testsuite/x.rs'
const BROWSER = { [PAGE]: 'browser::run(1)\n' }

test('a bugs commit with a browser test is refused; testfix, refactor and tools are not checked', () => {
  const w = world(BROWSER, 'bugs')
  assert.deepEqual(coveredCheck(w, BUILT).missing, [`${PAGE} (a page test in a bug or tools commit)`])
  assert.deepEqual(w.said, [`  built00 has a page test: ${PAGE}`])
  for (const lane of ['testfix', 'refactor', 'tools']) assert.deepEqual(coveredCheck(world(BROWSER, lane), BUILT).missing, [])
  assert.deepEqual(coveredCheck(world(CODE, 'bugs'), BUILT).missing, [])
})

test('a plain test, browser_group.rs and a removed browser test are no page test; an app commit is as before', () => {
  const same = { 'crates/prw/tests/testsuite/browser_group.rs': 'browser:: is the marker\n', 'crates/prw/tests/y.rs': 'plain\n', [PAGE]: null }
  assert.deepEqual(coveredCheck(world(same, 'bugs'), BUILT).missing, [])
  assert.deepEqual(pageTests([PAGE, 'crates/prw/tests/y.rs'], (f) => (f === PAGE ? 'browser::x' : 'plain')), [PAGE])
  assert.deepEqual(coveredCheck(world({ ...CODE, 'crates/prw/tests/testsuite/review_card_look.rs': 'reviewcard.js browser::x\n' }), BUILT).missing, [])
})

test('ship, feature lane: no test file goes to a fix session; its sha, covered, ships', async () => {
  const w = world(CODE)
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.equal(w.tasks[0], fixPrompt(uncovered(BUILT, ['no test file changed or added']), '../pr-watch-work/fix',
    '../pr-watch-work/dev'))
  assert.match(w.tasks[0], /fail without the change/)
  assert.ok(w.steps.includes(`push ${FIXED}`))
  assert.ok(!w.steps.includes(`push ${BUILT}`))
})

test('ship, feature lane: still uncovered after the fix session: parked with the list, nothing pushed', async () => {
  const w = world(CODE)
  w.files[FIXED] = { ...CODE, 'crates/prw/tests/testsuite/review_card_look.rs': '// nothing here\n' }
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.ok(w.steps.some((s) => s.startsWith('park.py First item. What it does. · its tests still leave code untested ' +
    'after a fix session (dashboard/ui/review/reviewcard.js (no changed test names it))')))
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
})

test('ship, bug lane: the same commit is not checked, no session, pushed', async () => {
  const w = world(CODE, 'bugs')
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.tasks, [])
  assert.ok(w.steps.includes(`push ${BUILT}`))
})

test('ship, bug lane: a browser test goes to one fix session; after it the sha has none, and ships', async () => {
  const w = world(BROWSER, 'bugs')
  w.files[FIXED] = { [PAGE]: 'plain\n' }
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.equal(w.tasks[0], fixPrompt(pageTested(BUILT, [`${PAGE} (a page test in a bug or tools commit)`]),
    '../pr-watch-work/fix', '../pr-watch-work/dev'))
  assert.ok(w.steps.includes(`push ${FIXED}`))
})

test('a file the commit removed has nothing to cover; chat.js is not named by sidechat.js', () => {
  const w = world({ 'dashboard/ui/x/x.js': null, ...TEST })
  assert.deepEqual(coveredCheck(w, BUILT), { missing: [], log: '' })
  const v = world({ 'dashboard/ui/chat/chat.js': 'x\n', 'crates/prw/tests/testsuite/pages.rs': 'sidechat.js is drawn\n' })
  assert.deepEqual(coveredCheck(v, BUILT).missing, ['dashboard/ui/chat/chat.js (no changed test names it)'])
  v.files[BUILT]['crates/prw/tests/testsuite/pages.rs'] = 'ui/chat/chat.js is drawn\n'
  assert.deepEqual(coveredCheck(v, BUILT).missing, [])
})
