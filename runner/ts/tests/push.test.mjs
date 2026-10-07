// The push and the release (runner/ts/push.ts) on a made-up world: under the ship lock, replayed over a main that
// moved, a push that fails waits for GitHub (1, 2, 4, 8, then every 10 min), said on its first try and every 6th, main
// moving meanwhile stops it, the lock let go whatever happens. The bash side: devboard/tests/test_shipping.py. Run by
// node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pushAndRelease, pushOnly, pushWait } from '../push.ts'
import { SHIP, shipKit } from './shipkit.mjs'

test('main did not move: pushed, its sha the last shipped, then released, all under the ship lock', async () => {
  const w = shipKit()
  assert.equal(await pushAndRelease(w, 'item'), true)
  assert.deepEqual(w.steps, ['hold', 'fetch', 'push item', 'shipped item', 'fetch', 'cut v1.3.0', 'let go'])
  assert.deepEqual(w.said, ['  pushed item to main', '  released v1.3.0'])
})

test('main moved: replayed over it in ../pr-watch-ship, and that sha pushed', async () => {
  const w = shipKit()
  w.moved = true
  assert.equal(await pushOnly(w, 'item'), true)
  assert.deepEqual(w.steps, ['fetch', 'ship tree', `rebase ${SHIP} item onto origin/main from `, "push item'",
    "shipped item'"])
  assert.deepEqual(w.said, ["  item replayed over main: item'", "  pushed item' to main"])
})

test('main moved and the replay could not: stopping, nothing pushed, nothing released, the lock let go', async () => {
  const w = shipKit()
  w.moved = true
  w.rebases = [false, false]
  w.sessions = [{ result: 'FAILED rebase · no' }]
  assert.equal(await pushAndRelease(w, 'abcdef0123'), false)
  assert.equal(w.said.at(-1), '  main moved under abcdef0: stopping (rebase by hand)')
  assert.ok(!w.steps.some((s) => s.startsWith('push') || s.startsWith('cut')))
  assert.equal(w.steps.at(-1), 'let go')
})

test('a push that fails waits 1, 2, 4, 8, then 10 min each, said on the first try and every 6th', async () => {
  const w = shipKit()
  w.pushes = Array(7).fill(false)
  assert.equal(await pushOnly(w, 'item'), true)
  assert.deepEqual(w.slept, [60, 120, 240, 480, 600, 600, 600])
  assert.deepEqual(w.said, ['  push failed (GitHub not reachable?): trying again every 1 min',
    '  push failed (GitHub not reachable?): trying again every 10 min', '  pushed item to main'])
  assert.deepEqual([1, 2, 3, 4, 5, 9].map(pushWait), [60, 120, 240, 480, 600, 600])
})

test('main moves while the push waits: stopping, nothing shipped', async () => {
  const w = shipKit()
  w.pushes = [false]
  w.sleep = () => {
    w.moved = true
  }
  assert.equal(await pushOnly(w, 'item'), false)
  assert.equal(w.said.at(-1), '  main moved under item while waiting: stopping')
  assert.ok(!w.steps.some((s) => s.startsWith('shipped')))
})

test('the lock is let go even when a step throws', async () => {
  const w = shipKit()
  w.push = () => {
    throw new Error('git is gone')
  }
  await assert.rejects(pushAndRelease(w, 'item'), /git is gone/)
  assert.equal(w.steps.at(-1), 'let go')
})
