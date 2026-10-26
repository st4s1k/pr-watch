// The push and the release (runner/ts/push.ts) on a made-up world: under the ship lock, replayed over a main that
// moved, a push that fails waits for GitHub (1, 2, 4, 8, then every 10 min), said on its first try and every 6th, main
// moving meanwhile replays it again (stopping only when it cannot), the lock let go whatever happens; a queue change pushed alone, replayed from its base,
// never released and never the last shipped. The bash side: shipreal.test.mjs. Run by
// node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pushAndRelease, pushOnly, pushQueueChange, pushWait, releaseAgain } from '../push.ts'
import { FIX, SHIP, shipKit } from './shipkit.mjs'

test('main did not move: pushed, its sha the last shipped, then released, all under the ship lock', async () => {
  const w = shipKit()
  assert.equal(await pushAndRelease(w, 'item'), true)
  assert.deepEqual(w.steps, ['hold', 'fetch', 'push item', 'shipped item', 'fetch', 'cut v1.3.0 at main0', 'let go'])
  assert.deepEqual(w.said, ['  pushed item to main', '  released v1.3.0'])
  assert.deepEqual(w.holds, [{ what: 'push and release of item', then: 'pushes item and releases' }])   // in the lock
})

test('a queue push and a bugs push each cut at once, also 10 min after the last tag', async () => {
  for (const [lane, version] of [['', 'v1.3.0'], ['bugs', 'v1.2.4']]) {
    const w = shipKit()
    w.lane = lane
    w.tagTime = w.now - 600
    assert.equal(await pushAndRelease(w, 'item'), true)
    assert.ok(w.steps.includes(`cut ${version} at main0`))
    assert.equal(w.said.at(-1), `  released ${version}`)
  }
})

test('the lane decides the bump: bugs the patch, the queue the minor, both in one cut the minor', async () => {
  const bugs = shipKit()
  bugs.lane = 'bugs'
  await pushAndRelease(bugs, 'item')
  assert.equal(bugs.said.at(-1), '  released v1.2.4')   // whatever the changelog says
  assert.equal(bugs.kind, '')
  const feature = shipKit()
  feature.changelog = '## Unreleased\n\n**Fixed**\n\n- A thing.\n\n## v1.2.3\n'
  await pushAndRelease(feature, 'item')
  assert.equal(feature.said.at(-1), '  released v1.3.0')
  const both = shipKit()
  both.lane = 'bugs'
  both.kind = 'minor'                               // a feature push whose cut did not land
  await pushAndRelease(both, 'item')
  assert.equal(both.said.at(-1), '  released v1.3.0')
})

test('a bugs push whose cut failed leaves its kind for the next cut', async () => {
  const w = shipKit()
  w.lane = 'bugs'
  w.cuts = [false]
  await pushAndRelease(w, 'item')
  assert.equal(w.kind, 'patch')
})

test('a testfix push cuts nothing and says pushed only', async () => {
  const w = shipKit()
  w.lane = 'testfix'
  w.kind = 'patch'
  assert.equal(await pushAndRelease(w, 'item'), true)
  assert.equal(w.kind, 'patch')
  assert.ok(!w.steps.some((s) => s.startsWith('cut')))
  assert.deepEqual(w.said, ['  pushed item to main'])
})

test('a release cut again holds the ship lock for that, in its words', () => {
  const w = shipKit()
  releaseAgain(w)
  assert.deepEqual(w.steps, ['hold', 'fetch', 'cut v1.3.0 at main0', 'let go'])
  assert.deepEqual(w.holds, [{ what: 'release again', then: 'releases main again' }])
})

test('main moved: replayed over it in ../pr-watch-work/ship, and that sha pushed', async () => {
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

test('main moves while the push waits: replayed over the new main, as on the first try, and pushed', async () => {
  const w = shipKit()
  w.pushes = [false]
  w.sleep = () => {
    w.moved = true
  }
  assert.equal(await pushOnly(w, 'item'), true)
  assert.deepEqual(w.steps, ['fetch', 'push item', 'fetch', 'ship tree', `rebase ${SHIP} item onto origin/main from `,
    "push item'", "shipped item'"])
  assert.deepEqual(w.said.slice(1), ["  item replayed over main: item'", "  pushed item' to main"])
})

test('main moves while the push waits and the replay cannot: stopping, nothing shipped', async () => {
  const w = shipKit()
  w.pushes = [false]
  w.rebases = [false, false]
  w.sessions = [{ result: 'FAILED rebase · no' }]
  w.sleep = () => {
    w.moved = true
  }
  assert.equal(await pushOnly(w, 'item'), false)
  assert.equal(w.said.at(-1), '  main moved under item: stopping (rebase by hand)')
  assert.ok(!w.steps.some((s) => s.startsWith('shipped')))
})

test('a queue change replayed once, main moving again while its push waits: only its own commit replayed again',
  async () => {
    const w = shipKit()
    w.moved = true
    w.pushes = [false]
    w.sleep = () => {
      w.isAncestor = (a, b) => b.endsWith("''")                       // main moved past queue' too
    }
    assert.equal(await pushQueueChange(w, 'queue', 'item'), "queue''")
    assert.deepEqual(w.steps.filter((s) => s.startsWith('rebase')), [`rebase ${SHIP} queue onto origin/main from item`,
      `rebase ${SHIP} queue' onto origin/main from `])
  })

test('the lock is let go even when a step throws', async () => {
  const w = shipKit()
  w.push = () => {
    throw new Error('git is gone')
  }
  await assert.rejects(pushAndRelease(w, 'item'), /git is gone/)
  assert.equal(w.steps.at(-1), 'let go')
})

test('a queue change on main: pushed alone under the ship lock, said, not released, not the last shipped', async () => {
  const w = shipKit()
  assert.equal(await pushQueueChange(w, 'queue12345', 'item'), 'queue12345')
  assert.deepEqual(w.steps, ['hold', 'fetch', 'push queue12345', 'let go'])
  assert.deepEqual(w.said, ['  pushed the queue change to main: queue12'])
  assert.deepEqual(w.holds, [{ what: 'queue change', then: 'pushes the queue change' }])
})

test('a queue change on an item main does not have as such: only the change replayed over main, that sha pushed', async () => {
  const w = shipKit()
  w.moved = true
  assert.equal(await pushQueueChange(w, 'queue', 'item'), "queue'")
  assert.deepEqual(w.steps, ['hold', 'fetch', 'ship tree', `rebase ${SHIP} queue onto origin/main from item`,
    "push queue'", 'let go'])
})

test('a queue change that does not replay: none pushed, the lock let go', async () => {
  const w = shipKit()
  w.moved = true
  w.rebases = [false, false]
  w.sessions = [{ result: 'FAILED rebase · no' }]
  assert.equal(await pushQueueChange(w, 'queue', 'item'), '')
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
  assert.equal(w.steps.at(-1), 'let go')
})

test('main moves while the rebase session runs: its result is replayed over the new main, then pushed', async () => {
  const w = shipKit()
  w.moved = true
  w.rebases = [false, true]                                           // the first clashes, the replay over the new main goes
  w.sessions = [{ result: "READY item' rebase" }]
  let main = 'main0'
  w.resolve = () => main
  w.isAncestor = (a, b) => (b === 'item' ? false : a === main && b === "item'" ? main === 'main0' : b === "item''")
  const session = w.session
  w.session = async (...args) => {
    main = 'main1'                                                    // the other runner pushed meanwhile
    return session(...args)
  }
  assert.equal(await pushOnly(w, 'item'), true)
  assert.deepEqual(w.steps.filter((s) => s.startsWith('rebase') || s.startsWith('push')), [
    `rebase ${SHIP} item onto origin/main from `, `rebase ${FIX} item onto origin/main from fork`,
    `rebase ${SHIP} item' onto origin/main from `, "push item''"])
})
