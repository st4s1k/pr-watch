// An item moved onto a main that moved (runner/ts/rebase.ts) on a made-up world: git's rebase first, a clash settled
// by one short session in the fix folder, its answer kept only when it sits on top of main, a dropped network the same
// rebase again later (5 min, doubled up to an hour), the session's task (no test run in it). The bash side:
// shipreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { rebaseFix, rebasePrompt, replay } from '../rebase.ts'
import { DEV, FIX, shipKit } from './shipkit.mjs'

test("git's rebase goes: the rebased sha, checked out there, no session", async () => {
  const w = shipKit()
  assert.equal(await replay(w, DEV, 'item', 'shipped0', 'base0'), "item'")
  assert.deepEqual(w.steps, [`rebase ${DEV} item onto shipped0 from base0`])
  assert.deepEqual(w.said, [])
})

test('a clash: given up there, one session settles it in the fix folder, then checked out there', async () => {
  const w = shipKit()
  w.moved = true
  w.rebases = [false, false]
  w.sessions = [{ result: 'READY settled rebase' }]
  assert.equal(await replay(w, DEV, 'item', 'shipped0', 'base0'), 'settled')
  assert.deepEqual(w.steps, [`rebase ${DEV} item onto shipped0 from base0`, `abort ${DEV}`, 'fix tree item',
    `rebase ${FIX} item onto shipped0 from base0`, 'session rebase', `checkout ${DEV} settled`])
  assert.deepEqual(w.said, ['  item clashes with main (CHANGELOG.md app/x.py): a short session settles it'])
  assert.equal(w.tasks[0], rebasePrompt('item', 'shipped0', 'base0', '../pr-watch-work/fix'))
})

test('no <from>: the commits not on <onto> for git, and from where they fork for the session', async () => {
  const w = shipKit()
  w.rebases = [false, false]
  w.sessions = [{ result: 'READY settled rebase' }]
  await replay(w, '/w/pr-watch-work/ship', 'item', 'origin/main', '')
  assert.equal(w.steps[0], 'rebase /w/pr-watch-work/ship item onto origin/main from ')
  assert.equal(w.steps[3], `rebase ${FIX} item onto origin/main from fork`)
})

test('an answer that is not on top of main, or no answer: given up, nothing checked out', async () => {
  for (const result of ['READY elsewhere rebase', 'FAILED rebase · both sides rewrote it', '']) {
    const w = shipKit()
    w.moved = true
    w.rebases = [false, false]
    w.sessions = [{ result }]
    assert.equal(await replay(w, DEV, 'item', 'shipped0', 'base0'), '')
    assert.deepEqual(w.steps.slice(-2), ['session rebase', `abort ${FIX}`])
  }
})

test('the network dropped the session: the same rebase again in 5 min, then 10, until it goes', async () => {
  const w = shipKit()
  w.rebases = [false, false]                        // the third goes
  w.sessions = [{ offline: true }, { offline: true }]
  assert.equal(await rebaseFix(w, 'item', 'shipped0', 'base0'), "item'")
  assert.deepEqual(w.slept, [300, 600])
  assert.equal(w.steps.filter((s) => s === 'fetch').length, 2)
  assert.equal(w.said[1], '  the network or the API is down: the rebase again in 5 min')
  assert.equal(w.said[3], '  the network or the API is down: the rebase again in 10 min')
})

test('the login failed: the same rebase again at once, the login wait holds the next session', async () => {
  const w = shipKit()
  w.rebases = [false]                               // the second goes
  w.sessions = [{ login: true }]
  assert.equal(await rebaseFix(w, 'item', 'shipped0', 'base0'), "item'")
  assert.deepEqual(w.slept, [])
  assert.equal(w.said[1], '  the login failed: the rebase again once it works')
})

test('the waits double up to an hour', async () => {
  const w = shipKit()
  w.rebases = Array(9).fill(false)
  w.sessions = Array(8).fill({ offline: true })
  await rebaseFix(w, 'item', 'shipped0', 'base0')
  assert.deepEqual(w.slept, [300, 600, 1200, 2400, 3600, 3600, 3600, 3600])
})

test("the session's task names the fix folder, the commits, main, and its one last line", () => {
  const task = rebasePrompt('abc', 'origin/main', 'fork', '../pr-watch-work/bugfix')
  assert.match(task, /^A rebase stopped with conflicts in \.\.\/pr-watch-work\/bugfix: the queue item abc \(commits fork\.\.abc\) /)
  assert.match(task, /In \.\.\/pr-watch-work\/bugfix only: resolve each conflict/)
  assert.doesNotMatch(task, /pr-watch-work\/fix/)
  assert.match(task, /is being moved onto origin\/main \(main, or the item before it after a fix\)\./)
  assert.match(task, /keep origin\/main's\. CHANGELOG\.md: /)
  assert.match(task, /End with exactly one last line: READY <full sha of the rebased item> rebase, or FAILED rebase · <why>\.$/)
})

test("the session's task runs no tests: a parse check only, as the build's (the tests job tests each release)", () => {
  const task = rebasePrompt('abc', 'origin/main', 'fork', '../pr-watch-work/fix')
  assert.doesNotMatch(task, /run\.sh|TEST_JOBS|unittest|pytest|node --test/)
  assert.match(task, /still parse \(python3 -m py_compile, bash -n\)/)
  assert.match(task, /Run no tests at all, not even a module or a test file: the tests job tests each release\./)
})
