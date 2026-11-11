// VIP, the loop's side (runner/ts/vip.ts): the lane's marks are state/vip-<lane>.json, a list in mark order. A mark whose
// item left the queue goes away. A pending old build-now file becomes the first mark. A mark stays while its item has more
// parts. The two commands, vip and unvip, are Rust's (board-window/tests/vip.rs). The loops: buildloop.test.mjs, and
// board-window/tests/toolsloop.rs for the tools runner's.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { liveVip, marks, moreParts, vipDone, vipFile as vipFileOf } from '../vip.ts'
const vipFile = (lane) => vipFileOf(lane, false)   // these worlds have no state/.lane-ids: the old names

const world = (files = {}) => {
  const w = { files: { ...files },
    read: (n) => w.files[n] ?? '', write: (n, t) => { w.files[n] = t }, remove: (n) => { delete w.files[n] } }
  return w
}
const titles = (w, lane = 'queue') => marks(w, lane).map((m) => m.title)
const mark = (item, title) => ({ item, title, who: 'you', at: 'x' })
const FIRST = mark('first-item', 'First item.')
const listOf = (...list) => ({ [vipFile('queue')]: JSON.stringify(list) })   // the marks file, as the command writes it

test('liveVip drops the mark of an item that left the queue and skips one being shipped; vipDone removes one', () => {
  const w = world(listOf(mark('gone', 'Gone.'), FIRST, mark('second-item', 'Second item.')))
  const shipping = (t) => t === 'First item.'
  assert.equal(liveVip(w, 'queue', ['first-item', 'second-item'], shipping)?.title, 'Second item.')
  assert.deepEqual(titles(w), ['First item.', 'Second item.'])   // the gone one is written out, the shipping one stays
  assert.equal(liveVip(w, 'queue', ['first-item', 'second-item'], () => false)?.title, 'First item.')
  vipDone(w, 'queue', 'first-item')
  assert.deepEqual(titles(w), ['Second item.'])
  assert.equal(liveVip(w, 'queue', ['elsewhere'], () => false), null)
  assert.ok(!(vipFile('queue') in w.files))
  w.files = listOf(FIRST)
  assert.equal(liveVip(w, 'queue', [], () => false), null)   // a queue read empty drops nothing
  assert.deepEqual(titles(w), ['First item.'])
})

test('a pending old build-now file becomes the first mark and is removed', () => {
  const old = JSON.stringify({ item: 'second-item', title: 'Second item.', who: 'you', at: 'x', started: true })
  const w = world({ 'build-now-queue.json': old, ...listOf(FIRST) })
  assert.deepEqual(titles(w), ['Second item.', 'First item.'])   // before the marks made since
  assert.ok(!('build-now-queue.json' in w.files))
  const again = world({ 'build-now-queue.json': old, [vipFile('queue')]: JSON.stringify([{ item: 'second-item', title: 'Second item.', who: 'you', at: 'y' }]) })
  assert.equal(marks(again, 'queue').length, 1)           // already marked: not twice
  assert.ok(!('build-now-queue.json' in again.files))
})

test('a mark stays while the item has more parts, by its "Built in N parts" and "Part K built" lines', () => {
  const part = (n) => `Part ${n} built 2026-11-03: words.\n`
  const three = 'Built in 3 parts.\n'
  assert.equal(moreParts(three + part(1)), true)
  assert.equal(moreParts(three + part(1) + part(2)), true)
  assert.equal(moreParts(three + part(1) + part(2) + part(3)), false)
  assert.equal(moreParts(three + "Part 1, first slice built.\nPart 2, second slice built.\n"), true)   // slice lines count
  assert.equal(moreParts(three + "Part 1, a built.\nPart 2, b built.\nPart 3, c built.\n"), false)
  assert.equal(moreParts('**Plain.** *(S · feature)* Words.\n'), false)   // no "Built in" line: as before
  const w = world(listOf(FIRST))
  vipDone(w, 'queue', 'first-item', three + part(1))
  assert.deepEqual(titles(w), ['First item.'])
  vipDone(w, 'queue', 'first-item', three + part(1) + part(2) + part(3))
  assert.deepEqual(titles(w), [])
})
