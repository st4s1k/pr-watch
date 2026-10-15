// The tests job's loop (runner/ts/testsloop.ts) on a made-up world: Stop ends it, a tag tested already or none is idle,
// Pause holds a new tag (the tests job's own Pause too) and Resume tests the newest, a release that passed or failed
// (its failures queued, or left to a newer release's run), a run the Mac slept through again at once, a release not
// checked out (untested, tried again) or checked out once a stale lock is gone, a step after the suite that fails, a
// nap between looks. The bash side: devboard/tests/test_testsjob.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { testsJob, testsLook } from '../testsloop.ts'
import { testsWorld } from '../testsworld.mjs'
import { folders } from '../world.mjs'
import { tempDir } from './tempdir.mjs'
import { NAP } from '../waits.ts'

const D = '-'.repeat(70)
const E = '='.repeat(70)
const PASSED = ['ALL CHECKS PASSED (Ran 900 tests)']
// A full run where test_a failed; its rerun alone failed too
const FAILED = ['== tests', E, 'FAIL: test_a (tests.test_x.A)', D, 'Traceback (most recent call last):', 'AssertionError: no',
  '', '== failed: test_x', 'Ran 900 tests in 500s', 'SOME CHECKS FAILED']
const AGAIN = [...FAILED.slice(0, 7), 'Ran 1 test in 1s', 'SOME CHECKS FAILED']

// A made-up world: the tags it gives one after another (the last stays), the runs' outputs (none left: passed), the
// sleep each run held, Stop pressed after <stopAfter> naps, what each checkout says (none left: done) and the lock;
// what it said, the tests job's steps, the naps, the items, the tag tested last (done), the lock removed
function world({ tags = ['v1.2.0'], tested = '', paused = false, stopped = false, runs = [], slept = [], stopAfter = 0,
  gits = [], lock = null } = {}) {
  const w = {
    said: [], steps: [], naps: [], added: [], done: tested, unlocked: false,
    now: () => new Date(2026, 9, 7, 14, 41),
    queue: () => '',
    add: (item) => (w.added.push(item), { ok: true, said: 'bugs place 1 of 1' }),
    say: (line) => w.said.push(line),
    testsJob: (step, tag, detail) => w.steps.push([step, tag, detail].filter(Boolean).join(' ')),
    flakyLog: () => '',
    flaky: () => {},
    checkout: () => gits.shift() ?? '',
    indexLock: () => lock,
    unlock: () => { w.unlocked = true },
    changed: () => [],
    suiteLog: (sha) => `/s/suite-${sha.slice(0, 7)}.log`,
    run: () => runs.shift() ?? PASSED,
    seconds: () => 0,
    slept: () => slept.shift() ?? 0,
    stopped: () => stopped,
    paused: () => paused,
    newestTag: () => (tags.length > 1 ? tags.shift() : tags[0] ?? ''),
    commitOf: (tag) => 'c0ffee0' + tag,
    testedTag: () => w.done,
    tested: (tag) => { w.done = tag },
    nap: (s) => {
      w.naps.push(s)
      if (w.naps.length >= stopAfter) stopped = true
    },
  }
  return w
}

test('Stop ends it: off, and said', () => {
  const w = world({ stopped: true })
  assert.equal(testsLook(w), 'stopped')
  assert.deepEqual(w.steps, ['off'])
  assert.deepEqual(w.said, ['tests: stopped by you'])
})

test('no release, or the newest tested already: idle', () => {
  for (const w of [world({ tags: [] }), world({ tested: 'v1.2.0' })]) {
    assert.equal(testsLook(w), 'nap')
    assert.deepEqual([w.steps, w.said], [['idle'], []])
  }
})

test('paused: a new release waits for Resume, untested', () => {
  const w = world({ paused: true })
  assert.equal(testsLook(w), 'nap')
  assert.deepEqual([w.steps, w.said, w.done], [['paused v1.2.0'], [], ''])
})

test('at Resume the newest release is tested: the ones out while it was paused are covered by it', () => {
  const w = world({ tags: ['v1.2.0', 'v1.2.3'], paused: true })
  assert.equal(testsLook(w), 'nap')
  w.paused = () => false                            // Resume
  assert.equal(testsLook(w), 'nap')
  assert.deepEqual([w.steps, w.done], [['paused v1.2.0', 'running v1.2.3', 'passed v1.2.3'], 'v1.2.3'])
})

test("the tests job's own Pause holds it, as the top line's does; a runner's own does not", (it) => {
  const t = tempDir(it, 'testspause')
  const s = join(t, 'state')
  mkdirSync(s)
  const w = testsWorld({ ...folders({ HOME: t }), t, s, log: join(s, 'queue.log') })
  const held = (name) => {
    writeFileSync(join(s, name), '2026-10-15T03:18:00\n')
    const paused = w.paused()
    rmSync(join(s, name))
    return paused
  }
  assert.deepEqual([w.paused(), held('PAUSED-tests'), held('PAUSED'), held('PAUSED-bugs')], [false, true, true, false])
})

test('a release that passes: its run said, passed, tested', () => {
  const w = world()
  assert.equal(testsLook(w), 'nap')
  assert.deepEqual(w.said, ['tests v1.2.0: the full suite, beside the builds',
    '  suite c0ffee0: ALL CHECKS PASSED (Ran 900 tests) · 0 min', 'tests v1.2.0: passed'])
  assert.deepEqual(w.steps, ['running v1.2.0', 'passed v1.2.0'])
  assert.equal(w.done, 'v1.2.0')
})

test('a release that fails: what still fails alone is queued as a bug item', () => {
  const w = world({ runs: [FAILED, AGAIN] })
  assert.equal(testsLook(w), 'nap')
  assert.deepEqual(w.steps, ['running v1.2.0', 'failed v1.2.0', 'failed v1.2.0 test_x.A.test_a', 'queued v1.2.0 test_x.A.test_a'])
  assert.deepEqual(w.added.map((i) => i.title), ['test_x.A.test_a fails on v1.2.0.'])
  assert.equal(w.said.at(-1), '  tests v1.2.0: test_x.A.test_a: bugs place 1 of 1')
  assert.equal(w.done, 'v1.2.0')
})

test('a newer release out while it ran: nothing queued, its run decides', () => {
  const w = world({ tags: ['v1.2.0', 'v1.2.1'], runs: [FAILED, AGAIN] })
  testsLook(w)
  assert.deepEqual(w.added, [])
  assert.equal(w.said.at(-1), 'tests v1.2.0: failed; v1.2.1 is out already: its run queues what still fails')
  assert.deepEqual([w.steps.at(-1), w.done], ['failed v1.2.0', 'v1.2.0'])
})

test('a run the Mac slept through: no bugs, not tested, the same tag again at once', () => {
  const w = world({ runs: [FAILED], slept: [0, 3600] })
  assert.equal(testsLook(w), 'again')
  assert.deepEqual([w.added, w.done, w.steps], [[], '', ['running v1.2.0']])
})

const LOCKED = "fatal: Unable to create '/w/.git/index.lock': File exists."

test('a release that cannot be checked out: untested, idle, said once; the next look tries again and runs it', () => {
  const w = world({ gits: [LOCKED, LOCKED], lock: { minutes: 60, held: true } })
  const told = new Set()
  assert.equal(testsLook(w, told), 'nap')
  assert.deepEqual([w.steps, w.added, w.done, w.unlocked], [['idle'], [], '', false])
  assert.deepEqual(w.said, [`tests v1.2.0: no checkout, trying again: ${LOCKED}`])
  assert.equal(testsLook(w, told), 'nap')           // still held: not said again
  assert.deepEqual([w.steps, w.said.length, w.done], [['idle', 'idle'], 1, ''])
  assert.equal(testsLook(w, told), 'nap')           // its git ended: the suite runs
  assert.deepEqual([w.steps.slice(2), w.done], [['running v1.2.0', 'passed v1.2.0'], 'v1.2.0'])
  assert.equal(w.said[1], 'tests v1.2.0: the full suite, beside the builds')
})

test('a stale lock no git holds is removed, said, and the suite runs', () => {
  const w = world({ gits: [LOCKED], lock: { minutes: 34, held: false } })
  assert.equal(testsLook(w), 'nap')
  assert.equal(w.unlocked, true)
  assert.deepEqual(w.said.slice(0, 2), ['tests v1.2.0: removed an index.lock of 34 min in ../pr-watch-work/test that no git held',
    'tests v1.2.0: the full suite, beside the builds'])
  assert.deepEqual([w.steps, w.done], [['running v1.2.0', 'passed v1.2.0'], 'v1.2.0'])
})

test('a step after the suite that fails (queue-add.py, the disk) leaves the tag tested: the suite never runs again', () => {
  const w = world({ runs: [FAILED, AGAIN] })
  w.add = () => { throw new Error('ENOSPC') }
  assert.throws(() => testsLook(w), /ENOSPC/)
  assert.equal(w.done, 'v1.2.0')
})

test('the job: a nap of 2 min between looks, again at once after a sleep, until Stop', () => {
  const w = world({ runs: [FAILED], slept: [0, 3600], stopAfter: 2 })
  testsJob(w)
  assert.deepEqual(w.naps, [NAP, NAP])
  assert.equal(NAP, 120)
  assert.deepEqual(w.steps, ['running v1.2.0', 'running v1.2.0', 'passed v1.2.0', 'idle', 'off'])
})

test('the job says a release it cannot check out once, however many looks try it', () => {
  const w = world({ gits: [LOCKED, LOCKED, LOCKED], lock: { minutes: 60, held: true }, stopAfter: 3 })
  testsJob(w)
  assert.deepEqual(w.said, [`tests v1.2.0: no checkout, trying again: ${LOCKED}`, 'tests: stopped by you'])
  assert.deepEqual([w.naps.length, w.done], [3, ''])
})

test('checked out after all, then a run the Mac slept through, then no checkout again: said again, the run ends', () => {
  const w = world({ gits: [LOCKED, '', LOCKED], lock: { minutes: 1, held: false }, runs: [FAILED], slept: [0, 3600] })
  const told = new Set()
  testsLook(w, told)
  assert.equal(testsLook(w, told), 'again')
  assert.equal(testsLook(w, told), 'nap')
  assert.deepEqual(w.said.filter((l) => l.includes('no checkout')).length, 2)
  assert.equal(w.said.at(-1), `tests v1.2.0: no checkout, trying again: ${LOCKED}`)
})
