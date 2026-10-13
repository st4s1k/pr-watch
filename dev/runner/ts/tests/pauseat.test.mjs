// "Pause here" (runner/ts/pauseat.ts): the dev board's ‖ on a queue's row marks the item its runner pauses before
// (state/PAUSE-AT-<lane>, the item's title); just before that item would start, the mark becomes that runner's Pause
// and goes. The maintainer, 2026-10-13: "a pause button ... in the queue, any queue ... 'pause here' and a line".
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pauseAt } from '../control.ts'
import { pauseAtFile, pauseHere } from '../pauseat.ts'

const world = (files = {}) => {
  const w = { files: { ...files }, said: [], printed: [],
    read: (n) => w.files[n] ?? '', write: (n, t) => { w.files[n] = t }, remove: (n) => { delete w.files[n] },
    there: (n) => n in w.files, say: (l) => w.said.push(l), print: (l) => w.printed.push(l), now: () => new Date(2026, 9, 13, 23, 40, 5) }
  return w
}

test('the marked item about to start: that runner pauses before it, the mark gone, said once', () => {
  const w = world({ [pauseAtFile('bugs')]: 'test_mytickets.MyTickets.test_a_phone fails on v1.167.8\n' })
  assert.equal(pauseHere(w, 'bugs', 'test_mytickets.MyTickets.test_a_phone fails on v1.167.8.'), true)
  assert.equal(w.files['PAUSED-bugs'], '2026-10-13T23:40:05\n')
  assert.ok(!(pauseAtFile('bugs') in w.files))
  assert.deepEqual(w.said, ['paused before "test_mytickets.MyTickets.test_a_phone fails on v1.167.8.": your pause here; Resume goes on with it'])
})

test('another item, or no mark: nothing happens', () => {
  const w = world({ [pauseAtFile('queue')]: 'Move-out: the short passes' })
  assert.equal(pauseHere(w, 'queue', 'Move-out: core takes the last adapters.'), false)
  assert.equal(pauseHere(w, 'bugs', 'Move-out: the short passes.'), false)
  assert.deepEqual([Object.keys(w.files), w.said], [[pauseAtFile('queue')], []])
})

test('run-queue.sh pause-at <lane> <title> sets the mark, with no title takes it away; an unknown lane is refused', () => {
  const w = world()
  assert.equal(pauseAt(w, 'tools', 'The tests job runs only the tests a release covers'), 0)
  assert.equal(w.files[pauseAtFile('tools')], 'The tests job runs only the tests a release covers\n')
  assert.equal(pauseAt(w, 'tools', ''), 0)
  assert.ok(!(pauseAtFile('tools') in w.files))
  assert.equal(pauseAt(w, 'nope', 'x'), 2)
})
