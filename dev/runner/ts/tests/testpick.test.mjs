// What the tests job runs on a release (runner/ts/testpick.ts): when the night's run is due, a release's names from
// tests/changed.py's (ALL: every test), test_pages's Pictures left out, and the plan of a run. The loop that uses them:
// testsloop.test.mjs; the real world (git, tests/changed.py): devboard/tests/test_testsjob.py. Run by node's own test
// runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { lastNight, nightDue, planRun, releaseTests } from '../testpick.ts'

const AT = (d, h, m = 0) => new Date(2026, 9, d, h, m)

test("the night's run is due from 02:00, once: one ended since the last 02:00 is the night's", () => {
  assert.deepEqual([lastNight(AT(8, 2)), lastNight(AT(8, 1, 59)), lastNight(AT(8, 23, 59))], [AT(8, 2), AT(7, 2), AT(8, 2)])
  assert.equal(nightDue(AT(8, 2), AT(7, 3)), true)
  assert.equal(nightDue(AT(8, 1, 59), AT(7, 3)), false)
  assert.equal(nightDue(AT(8, 14), AT(8, 2, 40)), false)
  assert.equal(nightDue(AT(8, 14), null), true)     // none ever
  assert.equal(nightDue(AT(10, 9), AT(7, 3)), true) // nights the Mac slept through: one run
})

test('a release names what tests/changed.py names; ALL is every test; test_pages by its classes, Pictures left out', () => {
  const pages = ['Colours', 'Pages', 'Pictures']
  assert.deepEqual(releaseTests(['errors.tests.test_plugin', 'test_architecture'], [], pages),
    ['errors.tests.test_plugin', 'test_architecture'])
  assert.deepEqual(releaseTests(['ALL'], ['test_a', 'test_pages', 'errors.tests.test_plugin'], pages),
    ['test_a', 'test_pages.Colours', 'test_pages.Pages', 'errors.tests.test_plugin'])
  const every = ['test_a', 'errors.tests.test_plugin']                    // test_gone and test_old deleted
  assert.deepEqual(releaseTests(['test_gone', 'test_a.A.test_x', 'errors.tests.test_old', 'errors.tests.test_plugin'], every,
    []), ['test_a.A.test_x', 'errors.tests.test_plugin'])
  assert.deepEqual(releaseTests(['test_pages', 'test_pages.Pictures', 'test_pages.Pictures.test_readme'], [], pages),
    ['test_pages.Colours', 'test_pages.Pages'])
  assert.deepEqual(releaseTests(['test_pages'], [], []), ['test_pages'])   // its classes not read: whole, nothing skipped
  assert.deepEqual(releaseTests([], ['test_a'], pages), [])
})

test("a run's plan: the night's when due or nothing tested yet, else the changed files' tests", () => {
  const w = { changedSince: () => ['a.py'], covering: () => ['test_a'], everyTest: () => ['test_a', 'test_b'],
    pageClasses: () => [] }
  assert.deepEqual(planRun(w, 'sha', 'v1', true), { kind: 'nightly', tests: [], said: "the full suite, the night's run" })
  assert.equal(planRun(w, 'sha', '', false).kind, 'nightly')
  assert.deepEqual(planRun(w, 'sha', 'v1', false), { kind: 'changed', tests: ['test_a'],
    said: "the changed files' tests (1 file since v1)" })
  const empty = { ...w, changedSince: () => [], covering: () => { throw new Error('not asked') } }
  assert.deepEqual(planRun(empty, 'sha', 'v1', false).tests, [])
})
