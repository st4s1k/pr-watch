// A loop in node when node fails in it (runner/ts/untilstop.ts), on made-up worlds: the tests job and the errors loop
// say a failure once and try again after a nap, Stop meanwhile ending them with their words; a build loop that fails
// stops, said; its end as an exit status. The bash side: testsreal.test.mjs and buildreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { loopExit, untilStop } from '../untilstop.ts'

const loopWorld = (stopAt) => {
  const w = { said: [], naps: [], stopped: () => w.naps.length >= stopAt, paused: () => false,
    nap: (s) => w.naps.push(s), say: (l) => w.said.push(l) }
  return w
}

test('a loop that fails is said once while the same, tried again after 2 min, and Stop ends it with its words', async () => {
  const w = loopWorld(3)
  let runs = 0
  await untilStop(w, 'the tests job', 'tests: stopped by you', () => {
    runs++
    throw new Error('EISDIR: illegal operation on a directory')
  })
  assert.equal(runs, 3)
  assert.deepEqual(w.naps, [120, 120, 120])
  assert.deepEqual(w.said, ['  the tests job failed in node: Error: EISDIR: illegal operation on a directory',
    'tests: stopped by you'])
})

test('a loop that ends by itself ends; a loop that fails, then runs well, ends without Stop', async () => {
  const w = loopWorld(9)
  let runs = 0
  await untilStop(w, 'the errors loop', 'stopped by you', async () => {
    if (++runs === 1) throw new TypeError('x is not a function')
  })
  assert.deepEqual([runs, w.naps, w.said], [2, [120], ['  the errors loop failed in node: TypeError: x is not a function']])
})

test("a build loop's end as its exit status; node failing in it stops the runner, said", async () => {
  const said = []
  assert.equal(await loopExit((l) => said.push(l), async () => 'done'), 0)
  assert.equal(await loopExit((l) => said.push(l), async () => 'stopped'), 0)
  assert.equal(await loopExit((l) => said.push(l), async () => 'stopping'), 1)
  assert.equal(await loopExit((l) => said.push(l), async () => {
    throw new Error('git is gone\n    at somewhere')
  }), 1)
  assert.deepEqual(said, ['stopping: the loop failed in node (Error: git is gone)'])
})
