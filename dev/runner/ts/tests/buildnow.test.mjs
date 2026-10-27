// "Build now" (runner/ts/buildnow.ts): run-queue.sh build-now <lane> <item name or title start> writes the lane's request
// (state/build-now-<lane>.json: the item's file, who, when) and one queue.log line; no loop running, no such item or two
// that match: said, nothing written. A request whose item left the queue goes away. The loop's side: buildloop.test.mjs.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { buildNow, liveRequest, nowFile } from '../buildnow.ts'

const ITEMS = [
  { name: 'first-item', text: '**First item.** *(S · feature)* Words.\n' },
  { name: 'second-item', text: '**Second item.** *(M · feature)* Words.\n' },
  { name: 'second-other', text: '**Second other.** *(S · bug)* Words.\n' },
]
const world = (running = true, files = {}) => {
  const w = { files: { ...files }, said: [], printed: [],
    read: (n) => w.files[n] ?? '', write: (n, t) => { w.files[n] = t }, remove: (n) => { delete w.files[n] },
    say: (l) => w.said.push(l), print: (l) => w.printed.push(l), running: () => running, items: () => ITEMS,
    now: () => new Date(2026, 9, 27, 14, 5, 9) }
  return w
}

test('the command writes the lane\'s request (file name, title, who, when) and one queue.log line', () => {
  const w = world()
  assert.equal(buildNow(w, 'queue', 'Second item'), 0)
  assert.deepEqual(JSON.parse(w.files[nowFile('queue')]),
    { item: 'second-item', title: 'Second item.', who: 'you', at: '2026-10-27T14:05:09' })
  assert.deepEqual(w.said, ['build now: Second item. (by you)'])
})

test('a lane\'s line carries its tag; the file name works as well as the title start; tests is testfix', () => {
  const w = world()
  assert.equal(buildNow(w, 'bugs', 'second-other'), 0)
  assert.equal(buildNow(w, 'tests', 'first'), 0)
  assert.deepEqual(w.said, ['[bugs] build now: Second other. (by you)', '[testfix] build now: First item. (by you)'])
  assert.ok(nowFile('bugs') in w.files && nowFile('testfix') in w.files)
})

test('the tools lane is a build-now lane: its request file, its tag', () => {
  const w = world()
  assert.equal(buildNow(w, 'tools', 'first'), 0)
  assert.equal(JSON.parse(w.files[nowFile('tools')]).item, 'first-item')
  assert.deepEqual(w.said, ['[tools] build now: First item. (by you)'])
})

test('no loop running: said, nothing written; no such item, two that match, a wrong lane: refused', () => {
  const off = world(false)
  assert.equal(buildNow(off, 'queue', 'First'), 2)
  assert.match(off.printed[0], /not running: nothing started/)
  assert.deepEqual([off.files, off.said], [{}, []])
  const w = world()
  assert.equal(buildNow(w, 'queue', 'Nothing here'), 2)
  assert.equal(buildNow(w, 'queue', 'Second'), 2)
  assert.match(w.printed[1], /more than one item starts "Second"/)
  assert.equal(buildNow(w, 'nope', 'First'), 2)
  assert.equal(w.printed[2], 'no build loop nope: queue, bugs, testfix, tools')
  assert.deepEqual([w.files, w.said], [{}, []])
})

test('a request whose item left the queue goes away; one being shipped is not asked for', () => {
  const w = world(true, { [nowFile('queue')]: JSON.stringify({ item: 'gone', title: 'Gone.', who: 'you', at: 'x' }) })
  assert.equal(liveRequest(w, 'queue', ['first-item'], () => false), null)
  assert.ok(!(nowFile('queue') in w.files))
  w.files[nowFile('queue')] = JSON.stringify({ item: 'first-item', title: 'First item.', who: 'you', at: 'x' })
  assert.equal(liveRequest(w, 'queue', ['first-item'], (t) => t === 'First item.'), null)
  assert.ok(nowFile('queue') in w.files)
  assert.equal(liveRequest(w, 'queue', ['first-item'], () => false)?.title, 'First item.')
})
