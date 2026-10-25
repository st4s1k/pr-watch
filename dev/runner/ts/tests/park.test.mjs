// An item parked (runner/ts/park.ts) on a made-up world: its base's queue changes picked onto main with it (a clash
// said, the rest go on), park.py on the item its title (as its build started) names, else its build's subject, a build
// whose item neither names parked under its title anyway, refs/parked for a build, the commit pushed under the ship
// lock, the park's main the last shipped. The bash side: shipreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { KEPT, park } from '../park.ts'
import { shipKit } from './shipkit.mjs'

const WHY = 'it does not parse'

test("a build parked: its base's queue changes kept, the item moved, its build marked, pushed under the lock", () => {
  const w = shipKit()
  w.base = [{ sha: 'q1', subject: 'WORK.md: queued Next' }, { sha: 'b1', subject: 'First item. Built.' },
    { sha: 'g1', subject: 'WORK.md: groomed: 2 moved' }, { sha: 's1', subject: 'Skills: edits from other sessions' }]
  assert.equal(park(w, 'abcdef0123', WHY, ''), true)
  assert.deepEqual(w.steps, ['hold', 'fetch', 'park tree', 'keep q1', 'keep g1', 'keep s1',
    `park.py First item. What it does. · ${WHY} · abcdef0`, 'refs/parked/first-item abcdef0123',
    'commit parked First item.', 'shipped parked0', 'let go'])
  assert.deepEqual(w.said, [`  parked "First item.": ${WHY} (Waiting for the maintainer; the queue goes on)`])
  assert.deepEqual(w.holds, [{ what: 'park of abcdef0', then: 'pushes the park of abcdef0' }])
  assert.deepEqual(KEPT, ['WORK.md: queued', 'WORK.md: groomed', 'tests-work.md: queued', 'tests-work.md: groomed',
    'Skills: edits from other sessions'])
})

test('a queue change that clashes is said, and the park goes on', () => {
  const w = shipKit()
  w.base = [{ sha: 'q1abcdef99', subject: 'WORK.md: queued Next' }]
  w.clashes = ['q1abcdef99']
  assert.equal(park(w, 'abcdef0123', WHY, ''), true)
  assert.equal(w.said[0], '  park: could not keep q1abcde WORK.md: queued Next')
})

test("no build ('-'): the item its title names, nothing picked, no refs/parked", () => {
  const w = shipKit()
  w.base = [{ sha: 'q1', subject: 'WORK.md: queued Next' }]
  assert.equal(park(w, '-', WHY, 'Second item'), true)
  assert.deepEqual(w.steps.slice(0, 4), ['hold', 'fetch', 'park tree', `park.py Second item · ${WHY} · -`])
})

test('no build and no title: nothing parked (no subject would name the first item)', () => {
  const w = shipKit()
  assert.equal(park(w, '-', WHY, ''), false)
  assert.deepEqual(w.steps, ['hold', 'fetch', 'park tree', 'let go'])
  assert.deepEqual(w.said, ['  park: no queue item matches ""'])
})

test('a renamed item: found by the title its build started with, its subject never asked', () => {
  const w = shipKit()
  w.matches = (name) => name === 'Old title.'
  assert.equal(park(w, 'abcdef0123', WHY, 'Old title.'), true)
  assert.deepEqual(w.steps.filter((s) => s.startsWith('park.py')), [`park.py Old title. · ${WHY} · abcdef0`])
})

test("the title matches nothing: the item its build's subject names", () => {
  const w = shipKit()
  w.matches = (name) => name.startsWith('First item.')
  assert.equal(park(w, 'abcdef0123', WHY, 'Old title.'), true)
  assert.deepEqual(w.steps.filter((s) => s.startsWith('park.py')), [`park.py Old title. · ${WHY} · abcdef0`,
    `park.py First item. What it does. · ${WHY} · abcdef0`])
})

test('a build whose item nothing matches: parked under its first title anyway, the queue goes on', () => {
  const w = shipKit()
  w.matches = () => false
  assert.equal(park(w, 'abcdef0123', WHY, 'Gone item.'), true)
  assert.deepEqual(w.steps.slice(-5), [`park.py Gone item. · ${WHY} · abcdef0 · anyway`,
    'refs/parked/gone-item abcdef0123', 'commit parked Gone item.', 'shipped parked0', 'let go'])
  assert.deepEqual(w.said, [
    '  park: no queue item matches "Gone item.": parked under that title, nothing leaves the queue',
    `  parked "Gone item.": ${WHY} (Waiting for the maintainer; the queue goes on)`])
})

test('a build with no title (a park by hand) whose item nothing matches: said, nothing pushed', () => {
  const w = shipKit()
  w.matches = () => false
  assert.equal(park(w, 'abcdef0123', WHY, ''), false)
  assert.deepEqual(w.said, ['  park: no queue item matches "First item. What it does."'])
  assert.ok(!w.steps.some((s) => s.endsWith('anyway')))
})

test('no build and no item matches: said, nothing pushed (a title typed by hand)', () => {
  const w = shipKit()
  w.item = null
  assert.equal(park(w, '-', WHY, 'Gone item'), false)
  assert.deepEqual(w.said, ['  park: no queue item matches "Gone item"'])
  assert.ok(!w.steps.some((s) => s.endsWith('anyway')))
})

test('the push failed: said, the lock let go, nothing shipped; no worktree: said', () => {
  const w = shipKit()
  w.parked = false
  assert.equal(park(w, 'abc', WHY, ''), false)
  assert.deepEqual(w.steps.slice(-2), ['commit parked First item.', 'let go'])
  assert.deepEqual(w.said, ['  park: the push failed'])
  const none = shipKit()
  none.parkTree = () => false
  assert.equal(park(none, 'abc', WHY, ''), false)
  assert.deepEqual(none.said, ['  park: no worktree'])
})

test('the lock is taken before main is fetched, and let go when nothing is parked', () => {
  const w = shipKit()
  assert.equal(park(w, 'abc', WHY, ''), true)
  assert.deepEqual(w.steps.slice(0, 2), ['hold', 'fetch'])   // a wait for the lock cannot leave an old main
  const none = shipKit()
  assert.equal(park(none, '-', WHY, ''), false)
  assert.equal(none.steps.at(-1), 'let go')
})

test('in folder mode (queueParked), park moves the item to dev/queue/parked/<lane>/, marks refs/parked, and sets shipped to mainHead without a park worktree commit', () => {
  const w = shipKit()
  const calls = []
  w.mainHead = () => 'main-now'
  w.queueParked = (names, why, build) => {
    calls.push({ names, why, build })
    return { name: 'First item.', slug: 'first-item' }
  }
  assert.equal(park(w, 'abcdef0123', WHY, 'First item.'), true)
  assert.deepEqual(calls, [{ names: ['First item.', 'First item. What it does.'], why: WHY, build: 'abcdef0' }])
  assert.deepEqual(w.steps, ['hold', 'fetch', 'refs/parked/first-item abcdef0123', 'shipped main-now', 'let go'])
  assert.deepEqual(w.said, [`  parked "First item.": ${WHY} (dev/queue/parked; the queue goes on)`])
})

