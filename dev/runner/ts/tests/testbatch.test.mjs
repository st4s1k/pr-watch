// The tests runner's recheck and batch (runner/ts/testbatch.ts) on a made-up world: an item whose tests pass on main is
// done with no session; S items of one file go to one session, an M item never; a flaky item is never rechecked and a
// run that ran no test counts as failing; what the build prompt says for a batch.
// Run by node's own test runner (devboard/check.sh runner): node --test runner/ts/tests/testbatch.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { batchNote, failingOf, flaky, pickBatch, planBatchNote, recheck, retried, testsOf } from '../testbatch.ts'

const item = (n, size, tests = [], extra = '') => `${n}. **Item ${n}.** *(${size} · bug)* Found. ` +
  tests.map((t) => `\`tests/run.sh ${t}\``).join('; ') + ` ${extra}\n   Queued: 2026-10-24 10:00\n`
const list = (...items) => `## Queue (in order)\n\n${items.join('\n')}\n## Done\n`
const X = (n) => `test_x.A.test_${n}`

test('testsOf: each test once, in order; none when none', () => {
  assert.deepEqual(testsOf('Alone: `tests/run.sh a.B.test_c`; `tests/run.sh a.B.test_d`; `tests/run.sh a.B.test_c`.'),
    ['a.B.test_c', 'a.B.test_d'])
  assert.deepEqual(testsOf('no tests here'), [])
})

test('three S items of one file go to one session', () => {
  const work = list(item(1, 'S', [X(1)]), item(2, 'S', [X(2)]), item(3, 'S', [X(3)]), item(4, 'M', [X(4)]))
  assert.deepEqual(pickBatch(work, 'Queue').map((i) => i.title), ['Item 1.', 'Item 2.', 'Item 3.'])
})

test('an M item is never batched', () => {
  assert.equal(pickBatch(list(item(1, 'M', [X(1)]), item(2, 'S', [X(2)])), 'Queue').length, 1)
  assert.deepEqual(pickBatch(list(item(1, 'S', [X(1)]), item(2, 'M', [X(2)]), item(3, 'S', [X(3)])), 'Queue')
    .map((i) => i.title), ['Item 1.'])
})

test('five items at most, unless the next ones have the first one\'s test file', () => {
  const other = list(...[1, 2, 3, 4, 5, 6].map((n) => item(n, 'S', [`t${n}.A.test_a`])))
  assert.equal(pickBatch(other, 'Queue').length, 5)
  const same = list(...[1, 2, 3, 4, 5, 6, 7].map((n) => item(n, 'S', [X(n)])))
  assert.equal(pickBatch(same, 'Queue').length, 7)
  assert.deepEqual(pickBatch('', 'Queue'), [])
})

test('a page-test item goes alone, and a page test after the first ends the batch', () => {
  const page = (n) => item(n, 'S', [`test_pages.A.test_${n}`])
  assert.deepEqual(pickBatch(list(page(1), item(2, 'S', [X(2)])), 'Queue').map((i) => i.title), ['Item 1.'])
  assert.deepEqual(pickBatch(list(item(1, 'S', [X(1)]), item(2, 'S', [X(2)]), page(3), item(4, 'S', [X(4)])), 'Queue')
    .map((i) => i.title), ['Item 1.', 'Item 2.'])
})

test('a Retry alone item goes alone and no batch takes one after the first', () => {
  const marked = (n) => item(n, 'S', [X(n)], '\nRetry alone: its batch build made no commit for it')
  assert.deepEqual(pickBatch(list(marked(1), item(2, 'S', [X(2)])), 'Queue').map((i) => i.title), ['Item 1.'])
  assert.deepEqual(pickBatch(list(item(1, 'S', [X(1)]), marked(2), item(3, 'S', [X(3)])), 'Queue').map((i) => i.title),
    ['Item 1.'])
  assert.equal(retried(marked(1)), true)
  assert.equal(retried(item(1, 'S', [X(1)])), false)
})

const world = (answers) => {
  const w = { calls: [], dropped: [], said: [], recheck: (sha, tests) => (w.calls.push([sha, tests]), answers.shift() ?? []),
    dropItem: (title, why) => w.dropped.push([title, why]), say: (l) => w.said.push(l) }
  return w
}

test('an item whose tests pass on main is done with no session', () => {
  const w = world([[]])
  const left = recheck(w, pickBatch(list(item(1, 'S', [X(1)])), 'Queue'), 'abcdef0123')
  assert.deepEqual(left, [])
  assert.deepEqual(w.calls, [['abcdef0123', [X(1)]]])
  assert.deepEqual(w.dropped, [['Item 1.', 'passes on main abcdef0: done, no session']])
  assert.deepEqual(w.said, ['  passes on main abcdef0: done, no session (Item 1.)'])
})

test('an item that still fails is kept with only the tests that fail', () => {
  const w = world([[X(2)]])
  const left = recheck(w, pickBatch(list(item(1, 'S', [X(1), X(2)])), 'Queue'), 'abcdef0123')
  assert.deepEqual(left.map((i) => i.failing), [[X(2)]])
  assert.deepEqual(w.dropped, [])
})

test('a flaky item is never rechecked', () => {
  const w = world([[]])
  const left = recheck(w, pickBatch(list(item(1, 'S', [X(1)], 'Flaky: passes in the rerun.')), 'Queue'), 'abcdef0123')
  assert.equal(left.length, 1)
  assert.deepEqual(w.calls, [])
  assert.ok(flaky('Flaky: x') && !flaky('plain'))
})

test('a run with no test counts as failing: never dropped', () => {
  const w = { ...world([]), recheck: () => null }
  const left = recheck(w, pickBatch(list(item(1, 'S', [X(1)])), 'Queue'), 'abcdef0123')
  assert.deepEqual(left.map((i) => i.failing), [[X(1)]])
  assert.deepEqual(w.dropped, [])
})

test('failingOf: the tests of the log that failed; no Ran line is no run', () => {
  const ran = (n) => `Ran ${n} tests in 1.0s`
  const fail = 'FAIL: test_b (tests.mod.A)\nTraceback (most recent call last):\nAssertionError: x\n'
  assert.deepEqual(failingOf(['mod.A.test_a', 'mod.A.test_b'], ['', fail, ran(2), 'FAILED (failures=1)'], 1), ['mod.A.test_b'])
  assert.deepEqual(failingOf(['mod.A.test_a'], ['', ran(1), 'OK'], 0), [])
  assert.equal(failingOf(['mod.A.test_a'], ['no such file'], 1), null)
  assert.deepEqual(failingOf(['mod.A.test_a'], [ran(0), 'NO TESTS RAN'], 5), ['mod.A.test_a'])   // failed, none named: all
})

test('the build prompt\'s part for a batch, and for one item with failing tests', () => {
  const items = pickBatch(list(item(1, 'S', [X(1)]), item(2, 'S', [X(2)])), 'Queue').map((i) => ({ ...i, failing: i.tests }))
  const note = batchNote(items, 'abcdef0123')
  assert.match(note, /Your items, in this order: 1\. Item 1\. \(still failing on main abcdef0: test_x\.A\.test_1\) 2\. Item 2\./)
  assert.match(note, /Each commit's subject is its item's title exactly/)
  assert.match(batchNote(items.slice(0, 1), 'abcdef0123'), /^\n\nOn main abcdef0 only these still fail: test_x\.A\.test_1/)
  assert.equal(batchNote([{ ...items[0], failing: undefined }], 'abcdef0123'), '')
  assert.match(planBatchNote(items), /Plan these 2 items as one; name each item's cause with file:line/)
  assert.equal(planBatchNote(items.slice(0, 1)), '')
})

test('more than 3 items: the count is said first; STOP after the first item runs one test only', () => {
  const w = world([[], [], [], [], []])
  let stop = false
  w.recheck = (sha, tests) => (w.calls.push([sha, tests]), (stop = true), [])
  const batch = pickBatch(list(...[1, 2, 3, 4].map((n) => item(n, 'S', [X(n)]))), 'Queue')
  const left = recheck(w, batch, 'abcdef0123', () => stop)
  assert.equal(w.calls.length, 1)
  assert.equal(left.length, 3)
  assert.match(w.said[0], /^rechecking 4 queued tests on main abcdef0; a STOP ends it/)
})
