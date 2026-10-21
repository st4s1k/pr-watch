// The ticket sessions that wait for the Mac (runner/ts/macwait.ts) on a made-up world: the command's text read as a
// list (an older PR Watch's usage is no list), the hold's line for one session and for two, the line said once over
// many looks and "goes on" once after, a missing word said once and holding nothing.
// Run by node's own test runner (devboard/check.sh runner):
//   node --no-warnings --test runner/ts/tests/macwait.test.mjs
import assert from 'node:assert/strict'
import { beforeEach, test } from 'node:test'
import { forgetTold, holdLine, holds, holdWhile, MISSING, POLL, waiting, waitsOf } from '../macwait.ts'

const ONE = { pid: 7, since: '2026-10-21T13:17:00', folder: '/w/ABC-101', key: 'ABC-101' }
const TWO = { pid: 8, since: '2026-10-21T13:05:00', folder: '/w/ABC-202', key: null }

// A world that changes as it sleeps: <looks>, one a sleep, each a list (null: the word is missing); the last stays
function world(...looks) {
  const w = {
    said: [], slept: [],
    macWaits: () => looks[Math.min(w.slept.length, looks.length - 1)],
    say: (line) => w.said.push(line),
    sleep: (s) => w.slept.push(s),
  }
  return w
}

beforeEach(forgetTold)

test('the command text: a list, an empty one, usage text and nothing', () => {
  assert.deepEqual(waitsOf('[]'), [])
  assert.deepEqual(waitsOf(JSON.stringify([ONE])), [ONE])
  assert.equal(waitsOf('usage: pr-watch-ctl.sh <command>'), null)
  assert.equal(waitsOf('{"a": 1}'), null)
  assert.equal(waitsOf(null), null)
})

test('the line: the key, else the folder, with the time; two sessions say wait and the oldest time', () => {
  assert.equal(holdLine([ONE]), '  holds: ABC-101 waits for the Mac since 13:17')
  assert.equal(holdLine([ONE, TWO], 'tests: '), 'tests: holds: ABC-101, ABC-202 wait for the Mac since 13:05')
  assert.equal(holdLine([{ pid: 1, since: 'x' }]), '  holds: a session waits for the Mac')
})

test('a hold is said once over three looks, and "goes on" once after', () => {
  const w = world([ONE], [ONE], [ONE], [])
  holdWhile(w)
  assert.deepEqual(w.said, ['  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits'])
  assert.deepEqual(w.slept, [POLL, POLL, POLL])
})

test('no wait: nothing said, nothing slept', () => {
  const w = world([])
  const h = { said: '' }
  assert.equal(holds(w, h), false)
  assert.deepEqual([w.said, w.slept], [[], []])
})

test('a hold the stop ends: it returns without waiting for the end', () => {
  const w = world([ONE])
  holdWhile(w, { said: '' }, () => w.slept.length >= 2)
  assert.deepEqual(w.slept, [POLL, POLL])
})

test('a missing word holds nothing and says so once over two calls', () => {
  const w = world(null)
  assert.deepEqual(waiting(w), [])
  assert.deepEqual(waiting(w), [])
  assert.deepEqual(w.said, ['  ' + MISSING])
  assert.equal(holds(w, { said: '' }), false)
})
