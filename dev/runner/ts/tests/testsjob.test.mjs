// The runner's first part in TypeScript: tests-job.json as the tests job moves on (runner/ts/testsjob.ts), read back
// by the board through the same description (devboard/hooks/statefiles.ts). The bash side, node found and the file
// written: runqueue.test.mjs, testsreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { block } from '../../../devboard/hooks/reader/testsjob.ts'
import { testsJobFile } from '../../../devboard/hooks/statefiles.ts'
import { isTestsJobStep, testsJobNext } from '../testsjob.ts'

const AT = (h, m, s = 0) => new Date(2026, 9, 7, h, m, s)
const asRead = (file) => JSON.parse(JSON.stringify(file))          // as the board finds it on disk

test('running starts a suite afresh: its tag, since, no failed and no queued; the last result stays', () => {
  const old = testsJobFile({ state: 'failed', tag: 'v1.0.0', failed: ['a.A.test_x'], queued: ['a.A.test_x'],
    lastDone: { tag: 'v1.0.0', state: 'failed', at: '2026-10-07T09:00:00' } })
  assert.deepEqual(testsJobNext(old, 'running', 'v1.0.1', '', AT(10, 0, 5)), { state: 'running', at: '2026-10-07T10:00:05',
    tag: 'v1.0.1', since: '2026-10-07T10:00:05', failed: [], queued: [],
    lastDone: { tag: 'v1.0.0', state: 'failed', at: '2026-10-07T09:00:00' } })
})

test('passed says its minutes and becomes the last one done', () => {
  const running = testsJobNext({}, 'running', 'v1.0.1', '', AT(10, 0))
  const f = testsJobNext(running, 'passed', 'v1.0.1', '', AT(10, 38, 31))
  assert.equal(f.state, 'passed')
  assert.equal(f.minutes, 39)
  assert.deepEqual(f.lastDone, { tag: 'v1.0.1', state: 'passed', at: '2026-10-07T10:38:31' })
})

test("minutes round as Python's did: a half to the even one", () => {
  const running = testsJobNext({}, 'running', 'v1', '', AT(10, 0))
  assert.equal(testsJobNext(running, 'passed', '', '', AT(10, 2, 30)).minutes, 2)
  assert.equal(testsJobNext(running, 'passed', '', '', AT(10, 3, 30)).minutes, 4)
})

test('each failed test is added; queued adds to queued and stays failed', () => {
  let f = testsJobNext({}, 'running', 'v1.0.1', '', AT(10, 0))
  f = testsJobNext(f, 'failed', 'v1.0.1', '', AT(10, 40))
  f = testsJobNext(f, 'failed', 'v1.0.1', 'a.A.test_one', AT(10, 41))
  f = testsJobNext(f, 'queued', 'v1.0.1', 'a.A.test_one', AT(10, 41))
  f = testsJobNext(f, 'failed', 'v1.0.1', 'b.B.test_two', AT(10, 42))
  assert.equal(f.state, 'failed')
  assert.deepEqual(f.failed, ['a.A.test_one', 'b.B.test_two'])
  assert.deepEqual(f.queued, ['a.A.test_one'])
  assert.equal(f.lastDone.at, '2026-10-07T10:42:00')
})

test('idle, paused and off keep the rest; a tag not given keeps the one before; another detail is a note', () => {
  const done = testsJobNext(testsJobNext({}, 'running', 'v2', '', AT(10, 0)), 'passed', 'v2', '', AT(10, 30))
  const idle = testsJobNext(done, 'idle', '', '', AT(10, 32))
  assert.deepEqual(idle, { ...done, state: 'idle', at: '2026-10-07T10:32:00' })
  assert.equal(testsJobNext(idle, 'paused', 'v3', '', AT(10, 34)).tag, 'v3')
  assert.equal(testsJobNext(idle, 'off', '', 'stopped by you', AT(10, 36)).note, 'stopped by you')
})

test('idle after a suite cut off mid-run names the last one that ended, and the cut one is next', () => {
  const done = testsJobNext(testsJobNext({}, 'running', 'v1.125.1', '', AT(4, 0)), 'passed', 'v1.125.1', '', AT(4, 38))
  const cut = testsJobNext(done, 'running', 'v1.126.0', '', AT(4, 40))             // the job was killed in it
  const idle = testsJobNext(cut, 'idle', '', '', AT(5, 21))                          // then its checkout failed
  assert.equal(idle.tag, 'v1.125.1')
  const b = block(asRead(idle), [], AT(5, 22), true, {}, 'v1.126.0')
  assert.deepEqual([b.tag, b.result, b.next], ['v1.125.1', 'passed', 'v1.126.0'])
})

test('a suite whose start is unknown ends with no minutes and no last one done', () => {
  const f = testsJobNext({ state: 'running', tag: 'v1' }, 'passed', '', '', AT(10, 0))
  assert.equal(f.minutes, undefined)
  assert.equal(f.lastDone, undefined)
})

test('only the steps the tests job says are steps', () => {
  for (const s of ['running', 'idle', 'passed', 'failed', 'paused', 'off', 'queued']) assert.ok(isTestsJobStep(s), s)
  for (const s of ['', 'done', 'Running', 'queued ']) assert.ok(!isTestsJobStep(s), s)
})

test('the file as read: fields of another type, and bad files, read as less', () => {
  assert.deepEqual(testsJobFile(undefined), {})
  assert.deepEqual(testsJobFile('not json'), {})
  assert.deepEqual(testsJobFile([1, 2]), {})
  assert.deepEqual(testsJobFile({ state: 3, tag: 'v1', failed: ['a', 2, 'b'], minutes: '9', lastDone: { at: 'x' }, other: 1 }),
    { tag: 'v1', failed: ['a', 'b'] })
  assert.deepEqual(testsJobFile({ lastDone: { state: 'passed', at: '2026-10-07T10:00:00' } }).lastDone,
    { tag: null, state: 'passed', at: '2026-10-07T10:00:00' })
})

test('what the runner writes, the board reads: a failed run with its queued test, then idle', () => {
  let f = testsJobNext({}, 'running', 'v1.0.1', '', AT(10, 0))
  f = testsJobNext(f, 'failed', 'v1.0.1', '', AT(10, 40))
  f = testsJobNext(f, 'failed', 'v1.0.1', 'a.A.test_one', AT(10, 41))
  f = testsJobNext(f, 'queued', 'v1.0.1', 'a.A.test_one', AT(10, 41))
  const now = AT(10, 50)
  const failed = block(asRead(f), [], now, true)
  assert.equal(failed.result, 'failed')
  assert.equal(failed.minutes, 41)
  assert.deepEqual(failed.failed, [{ test: 'a.A.test_one', error: '', queued: true, already: false }])
  const idle = block(asRead(testsJobNext(f, 'idle', '', '', AT(10, 45))), [], now, true)
  assert.deepEqual([idle.state, idle.result, idle.tag, idle.at], ['idle', 'failed', 'v1.0.1', '10:41'])
})

test("running says the run's kind; the last one done keeps it, so idle shows the kind of the run it names", () => {
  let f = testsJobNext({ kind: 'nightly' }, 'running', 'v1.0.1', 'changed', AT(10, 0))
  assert.equal(f.kind, 'changed')
  f = testsJobNext(f, 'passed', 'v1.0.1', '', AT(10, 3))
  assert.deepEqual(f.lastDone, { tag: 'v1.0.1', state: 'passed', at: '2026-10-07T10:03:00', kind: 'changed' })
  const cut = testsJobNext(f, 'running', 'v1.0.2', 'nightly', AT(10, 5))   // cut off by Pause, then idle
  const idle = testsJobNext(cut, 'idle', '', '', AT(10, 6))
  assert.deepEqual([idle.kind, testsJobFile(asRead(idle)).lastDone.kind], ['nightly', 'changed'])
  assert.equal(block(asRead(idle), [], AT(10, 7), true).kind, 'changed')
  assert.equal(testsJobNext({ kind: 'changed' }, 'running', 'v1.0.1', '', AT(10, 0)).kind, undefined)   // none said
})
