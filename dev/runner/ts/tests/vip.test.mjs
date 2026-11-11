// VIP (runner/ts/vip.ts): run-queue.sh vip <lane> <item> adds the item to the lane's marks (state/vip-<lane>.json, a list
// in mark order) and writes one queue.log line; unvip takes it off. A second mark of one item changes nothing; no such
// item, two that match, a wrong lane: said, nothing written. A mark whose item left the queue goes away. A pending old
// build-now file becomes the first mark. The loop's side: buildloop.test.mjs, toolsloop.test.mjs.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { liveVip, marks, moreParts, unvip, vip, vipDone, vipFile as vipFileOf } from '../vip.ts'
const vipFile = (lane) => vipFileOf(lane, false)   // these worlds have no state/.lane-ids: the old names

const ITEMS = [
  { name: 'first-item', text: '**First item.** *(S · feature)* Words.\n' },
  { name: 'second-item', text: '**Second item.** *(M · feature)* Words.\n' },
  { name: 'second-other', text: '**Second other.** *(S · bug)* Words.\n' },
]
const world = (files = {}) => {
  const w = { files: { ...files }, said: [], printed: [],
    read: (n) => w.files[n] ?? '', write: (n, t) => { w.files[n] = t }, remove: (n) => { delete w.files[n] },
    say: (l) => w.said.push(l), print: (l) => w.printed.push(l), items: () => ITEMS,
    now: () => new Date(2026, 9, 27, 14, 5, 9) }
  return w
}
const titles = (w, lane = 'queue') => marks(w, lane).map((m) => m.title)

test('marks append in order (file name, title, who, when) with one queue.log line each; the same mark twice is one', () => {
  const w = world()
  assert.equal(vip(w, 'queue', 'Second item'), 0)
  assert.equal(vip(w, 'queue', 'first-item'), 0)
  assert.deepEqual(JSON.parse(w.files[vipFile('queue')])[0],
    { item: 'second-item', title: 'Second item.', who: 'you', at: '2026-10-27T14:05:09' })
  assert.deepEqual(titles(w), ['Second item.', 'First item.'])
  assert.equal(vip(w, 'queue', 'Second item'), 0)
  assert.deepEqual(titles(w), ['Second item.', 'First item.'])
  assert.deepEqual(w.said, ['VIP: Second item. (by you)', 'VIP: First item. (by you)'])
  assert.match(w.printed[2], /already VIP/)
})

test('the mark\'s line says first only when no older mark is queued, else after the one before it', () => {
  const w = world()
  vip(w, 'queue', 'second-item')
  assert.equal(w.printed[0], 'the runner builds "Second item." first, past the gate and Bugs; your Pause still holds it')
  vip(w, 'queue', 'first-item')
  assert.equal(w.printed[1], 'the runner builds "First item." after "Second item." (VIP 2 of 2), past the gate and Bugs; your Pause still holds it')
  const gone = world({ [vipFile('queue')]: JSON.stringify([{ item: 'gone', title: 'Gone.', who: 'you', at: 'x' }]) })
  vip(gone, 'queue', 'first-item')   // the older mark's item left the queue: it is not counted
  assert.match(gone.printed[0], / builds "First item." first,/)
})

test('a lane\'s line carries its tag; tests is testfix; tools is a VIP lane too', () => {
  const w = world()
  assert.equal(vip(w, 'bugs', 'second-other'), 0)
  assert.equal(vip(w, 'tests', 'first'), 0)
  assert.equal(vip(w, 'tools', 'first'), 0)
  assert.deepEqual(w.said, ['[bugs] VIP: Second other. (by you)', '[testfix] VIP: First item. (by you)', '[tools] VIP: First item. (by you)'])
  assert.ok(vipFile('bugs') in w.files && vipFile('testfix') in w.files && vipFile('tools') in w.files)
})

test('no such item, two that match, a wrong lane: refused, nothing written', () => {
  const w = world()
  assert.equal(vip(w, 'queue', 'Nothing here'), 2)
  assert.equal(vip(w, 'queue', 'Second'), 2)
  assert.match(w.printed[1], /more than one item starts "Second"/)
  assert.equal(vip(w, 'nope', 'First'), 2)
  assert.equal(w.printed[2], 'no build loop nope: queue, bugs, testfix, tools, refactor')
  assert.equal(unvip(w, 'queue', 'First'), 2)
  assert.deepEqual([w.files, w.said], [{}, []])
})

test('unvip drops one mark and says so; the file goes when the list is empty; not marked: 2', () => {
  const w = world()
  vip(w, 'queue', 'first-item')
  vip(w, 'queue', 'second-item')
  w.said.length = 0
  assert.equal(unvip(w, 'queue', 'Second item'), 0)
  assert.deepEqual(titles(w), ['First item.'])
  assert.deepEqual(w.said, ['un-VIP: Second item. (by you)'])
  assert.equal(unvip(w, 'queue', 'Second item'), 2)
  assert.match(w.printed.at(-1), /not VIP/)
  assert.equal(unvip(w, 'queue', 'First item'), 0)
  assert.ok(!(vipFile('queue') in w.files))
})

test('liveVip drops the mark of an item that left the queue and skips one being shipped; vipDone removes one', () => {
  const mark = (item, title) => ({ item, title, who: 'you', at: 'x' })
  const w = world({ [vipFile('queue')]: JSON.stringify([mark('gone', 'Gone.'), mark('first-item', 'First item.'), mark('second-item', 'Second item.')]) })
  const shipping = (t) => t === 'First item.'
  assert.equal(liveVip(w, 'queue', ['first-item', 'second-item'], shipping)?.title, 'Second item.')
  assert.deepEqual(titles(w), ['First item.', 'Second item.'])   // the gone one is written out, the shipping one stays
  assert.equal(liveVip(w, 'queue', ['first-item', 'second-item'], () => false)?.title, 'First item.')
  vipDone(w, 'queue', 'first-item')
  assert.deepEqual(titles(w), ['Second item.'])
  assert.equal(liveVip(w, 'queue', ['elsewhere'], () => false), null)
  assert.ok(!(vipFile('queue') in w.files))
  vip(w, 'queue', 'first-item')
  assert.equal(liveVip(w, 'queue', [], () => false), null)   // a queue read empty drops nothing
  assert.deepEqual(titles(w), ['First item.'])
})

test('a pending old build-now file becomes the first mark and is removed', () => {
  const old = JSON.stringify({ item: 'second-item', title: 'Second item.', who: 'you', at: 'x', started: true })
  const w = world({ 'build-now-queue.json': old })
  vip(w, 'queue', 'first-item')
  assert.deepEqual(titles(w), ['Second item.', 'First item.'])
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
  const w = world()
  vip(w, 'queue', 'first-item')
  vipDone(w, 'queue', 'first-item', three + part(1))
  assert.deepEqual(titles(w), ['First item.'])
  vipDone(w, 'queue', 'first-item', three + part(1) + part(2) + part(3))
  assert.deepEqual(titles(w), [])
})
