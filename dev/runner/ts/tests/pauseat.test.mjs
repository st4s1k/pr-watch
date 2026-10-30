// "Pause here" (runner/ts/pauseat.ts): the dev board's ‖ on a queue's row marks the item its runner waits before (the
// lane's own mark, the item's title); when the runner reaches that item it waits, with the reason "reached your Pause
// here", and the other lanes go on; the × or Resume ends it. The maintainer, 2026-10-13: "a pause button ... in the
// queue, any queue ... 'pause here' and a line".
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { held } from '../../../devboard/hooks/reader/holds.ts'
import { holdsOf, pause, pauseAt, resume } from '../control.ts'
import { pauseHere } from '../pauseat.ts'
import { controlWorld } from './controlkit.mjs'

// One lane's view of a made-up world: its mark, its wait (control.ts's setWait), its queue.log lines and naps
const laneOf = (w, state, id) => ({ mark: () => w.laneMark(state, 'pause-here'), waiting: () => holdsOf(w).holds.waiting[id] ?? '',
  setWait: (why) => w.update('holds.json', (r) => { (r.waiting ??= {})[id] = why; if (!why) delete r.waiting[id] }),
  say: (line) => w.said.push(line), sleep: (s) => w.slept.push(s) })

test('the marked item reached: the lane waits "reached your Pause here", said once, a look at a time', () => {
  const w = controlWorld()
  pauseAt(w, 'bugs', 'test_mytickets.MyTickets.test_a_phone fails on v1.167.8')
  const bugs = laneOf(w, 'bugs', 'bugs')
  assert.equal(pauseHere(bugs, 'test_mytickets.MyTickets.test_a_phone fails on v1.167.8.'), true)
  assert.equal(pauseHere(bugs, 'test_mytickets.MyTickets.test_a_phone fails on v1.167.8.'), true)   // the next look
  const why = 'reached your Pause here before "test_mytickets.MyTickets.test_a_phone fails on v1.167.8."'
  assert.deepEqual(w.said.filter((l) => l.startsWith('waits:')), [`waits: ${why}`])   // one queue.log line
  assert.deepEqual(held(holdsOf(w).holds, '', 'bugs'), { held: 'waiting', by: 'rule', why })
  assert.deepEqual(w.slept, [30, 30])
})

test('another lane goes on: its item is not the marked one', () => {
  const w = controlWorld()
  pauseAt(w, 'bugs', 'a bug')
  pauseAt(w, 'queue', 'Move-out: the short passes')
  assert.equal(pauseHere(laneOf(w, 'queue', 'app'), 'Move-out: core takes the last adapters.'), false)
  assert.equal(pauseHere(laneOf(w, 'tools', 'tools'), 'a bug'), false)
  assert.equal(pauseHere(laneOf(w, 'bugs', 'bugs'), 'a bug'), true)
  assert.deepEqual(['app', 'tools', 'bugs'].map((id) => held(holdsOf(w).holds, '', id).held), ['running', 'running', 'waiting'])
})

test('the × takes the line away and the lane goes on; so does Resume, which also ends a wait it did not see yet', () => {
  const w = controlWorld()
  const bugs = laneOf(w, 'bugs', 'bugs')
  pauseAt(w, 'bugs', 'a bug')
  assert.equal(pauseHere(bugs, 'a bug'), true)
  pauseAt(w, 'bugs', '')                            // the ×
  assert.equal(pauseHere(bugs, 'a bug'), false)
  assert.equal(held(holdsOf(w).holds, '', 'bugs').held, 'running')
  pauseAt(w, 'bugs', 'a bug')
  assert.equal(pauseHere(bugs, 'a bug'), true)
  assert.equal(resume(w, 'bugs'), 0)                // Resume of that runner
  assert.equal(w.laneMark('bugs', 'pause-here'), '')
  assert.equal(pauseHere(bugs, 'a bug'), false)
  assert.equal(held(holdsOf(w).holds, '', 'bugs').held, 'running')
})

test('"pause here" is no Pause: the lane is not paused, a Pause of its own is another hold', () => {
  const w = controlWorld()
  pauseAt(w, 'tools', 'an item')
  assert.deepEqual(holdsOf(w).holds.paused, {})
  pause(w, 'tools')
  assert.equal(held(holdsOf(w).holds, '', 'tools').held, 'paused')
})

test('run-queue.sh pause-at <lane> <title> sets the mark, with no title takes it away; an unknown lane is refused', () => {
  const w = controlWorld()
  assert.equal(pauseAt(w, 'tools', 'The tests job runs only the tests a release covers'), 0)
  assert.equal(w.laneMark('tools', 'pause-here'), 'The tests job runs only the tests a release covers')
  assert.equal(pauseAt(w, 'tools', ''), 0)
  assert.equal(w.laneMark('tools', 'pause-here'), '')
  assert.equal(pauseAt(w, 'nope', 'x'), 2)
})

test('Resume of a lane that has not reached its line leaves the line; the file of before still counts and is taken away', () => {
  const w = controlWorld({ files: { 'PAUSE-AT-bugs': 'an old title\n' } })
  pauseAt(w, 'bugs', 'a bug')
  pause(w, 'bugs')
  resume(w, 'bugs')                                 // it never reached the line
  assert.equal(w.laneMark('bugs', 'pause-here'), 'a bug')
  const bugs = laneOf(w, 'bugs', 'bugs')
  assert.equal(pauseHere({ ...bugs, mark: () => w.laneMark('bugs', 'pause-here') || w.read('PAUSE-AT-bugs').trim() }, 'a bug'), true)
  pauseAt(w, 'bugs', '')
  assert.equal(w.there('PAUSE-AT-bugs'), false)
})
