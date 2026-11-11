// The watchdog's look at the daily docs sweep (runner/ts/docsweep.ts) on a made-up world: started once a day in its own tmux
// session, held by a Pause, independent of the Features runner. The sweep itself and the item it queues:
// board-window/tests/docsweep.rs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { DAY, DOCS_SWEEP, docsLook } from '../docsweep.ts'

function lookWorld({ has = () => false, held = () => false, ago = null } = {}) {
  const w = {
    t: '/t', started: [], said: [],
    has, held,
    sweptAgo: () => ago,
    start: (name, cmd) => w.started.push([name, cmd]),
    say: (line) => w.said.push(line),
  }
  return w
}

test('docsLook starts it once a day', () => {
  const due = lookWorld({ ago: DAY + 60 })
  assert.equal(docsLook(due), true)
  assert.deepEqual(due.started, [[DOCS_SWEEP, '/t/run-queue.sh docsweep run']])
  assert.deepEqual(due.said, [`watchdog: started ${DOCS_SWEEP}`])
  const running = lookWorld({ has: (s) => s === DOCS_SWEEP, ago: null })
  assert.equal(docsLook(running), false)
  assert.deepEqual(running.started, [])
})

test('a Pause holds it', () => {
  const w = lookWorld({ held: () => true, ago: null })
  assert.equal(docsLook(w), false)
  assert.deepEqual(w.started, [])
})

test('it starts with the Features runner stopped', () => {
  const w = lookWorld({ has: () => false, ago: null })
  assert.equal(docsLook(w), true)
  assert.deepEqual(w.started, [[DOCS_SWEEP, '/t/run-queue.sh docsweep run']])
})

test('a session that died a minute ago is not run again for a day', () => {
  const w = lookWorld({ has: () => false, ago: 60 })
  assert.equal(docsLook(w), false)
  assert.deepEqual(w.started, [])
})
