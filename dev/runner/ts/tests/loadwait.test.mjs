// The tests runner's load guard (runner/ts/loadwait.ts) on a made-up world: over the limit it says "waiting: load N"
// once, sleeps a minute at a time and starts when the load is down; under it, it says and sleeps nothing; a STOP (the
// runner's file or Stop now) ends the wait. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { loadWait, LOAD_LOOK } from '../loadwait.ts'

// A world whose load goes through <loads>, one reading each time it is asked (the last one stays); <stopAt>: the sleep
// after which the runner's STOP file is there
function world(loads, limit = 20, stopAt = Infinity) {
  const w = { said: [], slept: [], reads: 0 }
  Object.assign(w, {
    stop: '/s/STOP-testfix',
    load: () => loads[Math.min(w.reads++, loads.length - 1)],
    loadLimit: () => limit,
    say: (line) => w.said.push(line),
    sleep: (n) => w.slept.push(n),
    stopped: () => '',
    came: (file) => file === w.stop && w.slept.length >= stopAt,
  })
  return w
}

test('load 25 over the limit 20: said once, a minute at a time, it starts when the load drops to 10', () => {
  const w = world([25, 31, 28, 10])
  loadWait(w)
  assert.deepEqual(w.said, ['waiting: load 25'])
  assert.deepEqual(w.slept, [LOAD_LOOK, LOAD_LOOK, LOAD_LOOK])
  assert.equal(LOAD_LOOK, 60)
})

test('load 10 under the limit: nothing said, no sleep', () => {
  const w = world([10])
  loadWait(w)
  assert.deepEqual([w.said, w.slept], [[], []])
})

test('a load of 20.4 shows as 20 and the limit itself starts', () => {
  const w = world([20, 20.4, 19])
  loadWait(w)
  assert.deepEqual([w.said, w.slept.length], [[], 0])
  const over = world([20.6, 19])
  loadWait(over)
  assert.deepEqual(over.said, ['waiting: load 21'])
})

test('a STOP while it waits ends the wait; so does Stop now', () => {
  const w = world([40], 20, 2)
  loadWait(w)
  assert.deepEqual(w.slept, [LOAD_LOOK, LOAD_LOOK])
  const now = world([40])
  now.stopped = () => '2026-10-22T09:00:00 now'
  loadWait(now)
  assert.deepEqual(now.slept, [])
})

test('the next wait says it again', () => {
  const w = world([25, 10, 30, 10])
  loadWait(w)
  loadWait(w)
  assert.deepEqual(w.said, ['waiting: load 25', 'waiting: load 30'])
})
