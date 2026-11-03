// The ticket sessions that wait for the Mac (runner/ts/macwait.ts) on a made-up world: the command's text read as a
// list (an older PR Watch's usage is no list), the hold's line for one session and for two, the line said once over
// many looks and "goes on" once after, a missing word said once and holding nothing.
// Run by node's own test runner (devboard/check.sh runner):
//   node --no-warnings --test runner/ts/tests/macwait.test.mjs
import assert from 'node:assert/strict'
import { beforeEach, test } from 'node:test'
import { failedLine, forgetTold, holdLine, holds, holdWhile, POLL, waiting, waitsOf } from '../macwait.ts'

const secs = (h, m) => new Date(2026, 9, 21, h, m).getTime() / 1000
const ONE = { pid: 7, since: secs(13, 17), folder: '/w/ABC-101', key: 'ABC-101' }
const TWO = { pid: 8, since: secs(13, 5), folder: '/w/ABC-202', key: null }

// A world that changes as it sleeps: <looks>, one a sleep, each a list ({ failed }); the last stays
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

test('the prw JSON: a list, an empty one, and no list', () => {
  assert.deepEqual(waitsOf({ version: 1, waits: [] }), [])
  assert.deepEqual(waitsOf({ version: 1, waits: [ONE] }), [ONE])
  assert.deepEqual(waitsOf({ version: 1 }), { failed: 'prw mac-waits gave no waits list' })
  assert.deepEqual(waitsOf(null), { failed: 'prw mac-waits gave no waits list' })
})

test('the line: the key, else the folder, with the time; two sessions say wait and the oldest time', () => {
  assert.equal(holdLine([ONE]), '  holds: ABC-101 waits for the Mac since 13:17')
  assert.equal(holdLine([ONE, TWO], 'tests: '), 'tests: holds: ABC-101, ABC-202 wait for the Mac since 13:05')
  assert.equal(holdLine([{ pid: 1, since: NaN, folder: '', key: null }]), '  holds: a session waits for the Mac')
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

test('a failed read holds nothing and says so once over two calls', () => {
  const w = world({ failed: 'prw is not found' })
  assert.deepEqual(waiting(w), [])
  assert.deepEqual(waiting(w), [])
  assert.deepEqual(w.said, ['  ' + failedLine('prw is not found')])
  assert.equal(failedLine('prw is not found'), 'mac-waits: prw is not found: the runners go on as before')
  assert.equal(holds(w, { said: '' }), false)
})
