// The tests job's checkout (runner/ts/checkout.ts) on a made-up world: a stale index.lock that no git holds removed and
// the checkout tried once more; a lock a git holds, a fresh one, none, or another error left as they are. The lock read
// for real: gitlock.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { checkout, STALE } from '../checkout.ts'

const SHA = 'abc1234def5678'
const LOCKED = "fatal: Unable to create '/w/pr-watch/.git/worktrees/pr-watch-test/index.lock': File exists."

// A made-up world: each checkout gives the next of <gits> (none left: done), its lock <lock>; what it said and did
function world({ gits = [], lock = null } = {}) {
  const w = {
    said: [], did: [],
    checkout: (sha) => (w.did.push('checkout ' + sha), gits.shift() ?? ''),
    indexLock: () => (w.did.push('look'), lock),
    unlock: () => w.did.push('unlock'),
    say: (line) => w.said.push(line),
  }
  return w
}

test('checked out at once: no lock looked at', () => {
  const w = world()
  assert.equal(checkout(w, SHA, 'v1.2.0'), '')
  assert.deepEqual([w.did, w.said], [['checkout ' + SHA], []])
})

test('a lock no git holds, older than 10 min: removed, said, tried once more', () => {
  const w = world({ gits: [LOCKED], lock: { minutes: 34, held: false } })
  assert.equal(checkout(w, SHA, 'v1.126.0'), '')
  assert.deepEqual(w.did, ['checkout ' + SHA, 'look', 'unlock', 'checkout ' + SHA])
  assert.deepEqual(w.said, ['tests v1.126.0: removed an index.lock of 34 min in ../pr-watch-work/test that no git held'])
  assert.equal(STALE, 10)
})

test('tried once more and it fails again: what git said then', () => {
  const w = world({ gits: [LOCKED, 'error: pathspec did not match'], lock: { minutes: 10, held: false } })
  assert.equal(checkout(w, SHA, 'v1.2.0'), 'error: pathspec did not match')
  assert.deepEqual(w.did, ['checkout ' + SHA, 'look', 'unlock', 'checkout ' + SHA])
})

test('a lock a git holds, one under 10 min, or none found: it stays, what git said', () => {
  for (const lock of [{ minutes: 60, held: true }, { minutes: 9, held: false }, null]) {
    const w = world({ gits: [LOCKED], lock })
    assert.equal(checkout(w, SHA, 'v1.2.0'), LOCKED)
    assert.deepEqual([w.did, w.said], [['checkout ' + SHA, 'look'], []])
  }
})

test('another error: no lock looked at', () => {
  const w = world({ gits: ['error: Your local changes would be overwritten by checkout:'], lock: { minutes: 60, held: false } })
  assert.equal(checkout(w, SHA, 'v1.2.0'), 'error: Your local changes would be overwritten by checkout:')
  assert.deepEqual(w.did, ['checkout ' + SHA])
})
