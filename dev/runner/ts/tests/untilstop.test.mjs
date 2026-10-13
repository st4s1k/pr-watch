// A loop in node when node fails in it (runner/ts/untilstop.ts) and the fix session by hand (fix.ts), on made-up
// worlds: the tests job and the errors loop say a failure once and try again after a nap, Stop meanwhile ending them
// with their words; a build loop that fails stops, said; its end as an exit status; a fix session that finishes ships
// its commit and the loop goes on, one that does not stops. The bash side: devboard/tests/test_testsjob.py and
// test_buildloop.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fixByHand } from '../fix.ts'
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

const fixWorld = (result, shipped = 'shipped') => {
  const w = { fix: '/w/pr-watch-work/fix', trees: [], tasks: [], ships: [], loops: 0, said: [],
    fixTree: (sha) => w.trees.push(sha),
    session: async (task, label) => {
      w.tasks.push([label, task])
      return { result, answer: '/a', limited: false, offline: false }
    },
    ship: async (sha) => {
      w.ships.push(sha)
      return shipped
    },
    loop: async () => {
      w.loops++
      return 0
    },
    say: (l) => w.said.push(l),
  }
  return w
}

test('a fix session by hand that finishes ships its commit, then the loop goes on', async () => {
  const w = fixWorld('READY fedcba987 fix')
  assert.equal(await fixByHand(w, 'abc1234', '/s/suite.log'), 0)
  assert.deepEqual([w.trees, w.ships, w.loops], [['abc1234'], ['fedcba987'], 1])
  assert.ok(w.tasks[0][1].startsWith('The full test suite failed for commit abc1234 (log: /s/suite.log).'))
  assert.ok(w.tasks[0][1].includes('The commit is checked out in ../pr-watch-work/fix: find the cause IN THIS CHANGE'))
  assert.equal(await fixByHand(fixWorld('READY f fix', 'parked'), 'abc1234', '/l'), 2)
})

test('a fix session by hand that does not finish stops', async () => {
  const w = fixWorld('FAILED fix · cannot')
  assert.equal(await fixByHand(w, 'abc1234', '/l'), 1)
  assert.deepEqual([w.ships, w.said], [[], ['stopping: the fix session did not finish']])
})
