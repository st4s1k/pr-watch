// An item parked (runner/ts/park.ts) on a made-up world: the queue folder's park on the item its title (as its build
// started) names, else its build's subject; refs/parked for a build; the last shipped sha main's head; nothing written
// to WORK.md; an item neither name finds: said, nothing marked. The bash side: shipreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { park, retryAlone } from '../park.ts'
import { shipKit } from './shipkit.mjs'

const WHY = 'it does not parse'

test('a park moves the item to parked/<lane>/ and writes no WORK.md: its build marked, main the last shipped', () => {
  const w = shipKit()
  assert.equal(park(w, 'abcdef0123', WHY, ''), true)
  assert.deepEqual(w.steps, ['hold', 'fetch', `park.py First item. What it does. · ${WHY} · abcdef0`,
    'refs/parked/first-item abcdef0123', 'shipped main0', 'let go'])
  assert.deepEqual(w.said, [`  parked "First item.": ${WHY} (dev/queue/parked; the queue goes on)`])
  assert.deepEqual(w.holds, [{ what: 'park of abcdef0', next: 'pushes the park of abcdef0' }])
  assert.deepEqual(w.written, {})
})

test("no build ('-'): the item its title names, no refs/parked", () => {
  const w = shipKit()
  assert.equal(park(w, '-', WHY, 'Second item'), true)
  assert.deepEqual(w.steps, ['hold', 'fetch', `park.py Second item · ${WHY} · -`, 'shipped main0', 'let go'])
})

test('no build and no title: nothing parked (no subject would name the first item)', () => {
  const w = shipKit()
  assert.equal(park(w, '-', WHY, ''), false)
  assert.deepEqual(w.steps, ['hold', 'fetch', 'let go'])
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

test('no item matches either name: said, nothing marked or shipped, the lock let go', () => {
  const w = shipKit()
  w.matches = () => false
  assert.equal(park(w, 'abcdef0123', WHY, 'Gone item.'), false)
  assert.deepEqual(w.said, ['  park: no queue item matches "Gone item."'])
  assert.ok(!w.steps.some((s) => s.startsWith('refs/parked') || s.startsWith('shipped')))
  assert.equal(w.steps.at(-1), 'let go')
})

test('the queue folder did not take the park: said, nothing shipped', () => {
  const w = shipKit()
  w.parked = false
  assert.equal(park(w, 'abc', WHY, ''), false)
  assert.deepEqual(w.said, ['  park: no queue item matches "First item. What it does."'])
  assert.ok(!w.steps.some((s) => s.startsWith('shipped')))
})

test('the lock is taken before main is fetched', () => {
  const w = shipKit()
  assert.equal(park(w, 'abc', WHY, ''), true)
  assert.deepEqual(w.steps.slice(0, 2), ['hold', 'fetch'])   // a wait for the lock cannot leave an old main
})

test('retryAlone holds the ship lock and says it; false when no item matches', () => {
  const w = shipKit()
  assert.equal(retryAlone(w, 'First item.', 'no commit'), true)
  assert.deepEqual(w.steps, ['hold', 'fetch', 'retry.py First item. · no commit', 'shipped main0', 'let go'])
  assert.deepEqual(w.said, ['  retry alone "First item.": no commit (top of the queue, built alone next)'])
  const none = shipKit()
  none.matches = () => false
  assert.equal(retryAlone(none, 'Gone item.', 'no commit'), false)
  assert.deepEqual(none.said, ['  retry: no queue item matches "Gone item."'])
  assert.ok(!none.steps.some((s) => s.startsWith('shipped')))
  assert.equal(none.steps.at(-1), 'let go')
})
