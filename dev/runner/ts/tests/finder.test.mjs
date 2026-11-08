// The Refactor lane's finder pass (runner/ts/finder.ts) on a made-up world: an empty Refactor queue gets items from a fixed
// measure fixture, worst first and at most three; a measure with no number is not queued; a queue with an item gets none.
//   node --no-warnings --test runner/ts/tests/finder.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { findItem, finderPass, MOST_ITEMS } from '../finder.ts'

const FIXTURE = [
  { kind: 'lint', what: 'clippy::too_many_lines', number: 14 },
  { kind: 'file', what: 'crates/core/src/big.rs', number: 1800 },
  { kind: 'slow', what: 'cargo nextest', number: 0 },       // no number: no item
  { kind: 'function', what: 'run_all', number: 210 },
  { kind: 'lint', what: 'clippy::must_use_candidate', number: 9 },
]

function world({ queued = 0, measures = FIXTURE } = {}) {
  const w = { added: [], said: [], queued: () => queued, measures: () => measures, now: () => new Date(2026, 10, 8, 4, 12),
    add: (item) => {
      w.added.push(item)
      return { ok: true, said: 'refactor place 1 of 1' }
    },
    say: (line) => w.said.push(line) }
  return w
}

test('an empty Refactor queue gets items from the measures: the first three with a number', () => {
  const w = world()
  finderPass(w)
  assert.equal(w.added.length, MOST_ITEMS)
  assert.deepEqual(w.added.map((i) => i.title), ['Clear the clippy pedantic lint clippy::too_many_lines (14).',
    'Split crates/core/src/big.rs (1800 lines).', 'Cut run_all into smaller functions (210 lines).'])
  assert.match(w.added[0].text, /^\*\*Clear .*\*\* \*\(S · behaviour\)\* .*14 lints cleared.*tests pass unchanged\.\n$/)
})

test('a measure with no number is not an item', () => {
  assert.equal(findItem({ kind: 'slow', what: 'cargo nextest', number: 0 }, '2026-11-08 04:12'), null)
  assert.equal(findItem({ kind: 'slow', what: 'cargo nextest', number: NaN }, '2026-11-08 04:12'), null)
  assert.match(findItem({ kind: 'slow', what: 'cargo nextest', number: 40 }, '2026-11-08 04:12').text, /40 s saved/)
})

test('a Refactor queue with an item gets nothing, and no measure is read', () => {
  const w = world({ queued: 1 })
  w.measures = () => assert.fail('read the measures')
  finderPass(w)
  assert.deepEqual(w.added, [])
})

test('no measure with a number is one line and no item', () => {
  const w = world({ measures: [{ kind: 'file', what: 'a.rs', number: 0 }] })
  finderPass(w)
  assert.deepEqual(w.added, [])
  assert.equal(w.said.length, 1)
})
