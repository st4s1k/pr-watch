// queuedir fold: queued items folded into one new item. Made-up clones (queuekit.mjs).
// Run: node --test runner/ts/tests/queuedirfold.test.mjs
import assert from 'node:assert/strict'
import { appendFileSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { writePair } from '../item.mjs'
import { git, queueClone } from './queuekit.mjs'

const ok = (ran) => assert.equal(ran.status, 0, ran.stderr)
const json = (k, ...rel) => ({ needs: [], ...JSON.parse(k.read(k.tools, 'queue', ...rel)) })   // an empty list is left out of the file
const base = (id, title, extra = {}) => ({ id, title, size: 'S', kind: 'behaviour', lane: 'tools', content: [`items/${id}.md`], confirmed: [],
  waits: [], needs: [], queued: '2026-11-08 10:00', steps: [], ...extra })

// Tools items: p1 and p2 to fold (p2 needs p1 and out), q needs part 2 of p1, r waits on out only
function world(t) {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const root = join(k.tools, 'queue')
  writePair(root, 'queued', base('p1', 'Part one.', { confirmed: ['yes one'], queued: '2026-11-08 12:00' }), 'Words one.\n')
  writePair(root, 'queued', base('p2', 'Part two.', { confirmed: ['yes two'], needs: ['p1', 'out'], queued: '2026-11-08 09:00', pinned: true }), 'Words two.\n')
  writePair(root, 'queued', base('q', 'Q.', { needs: ['p1#2'] }), 'Words of Q.\n')
  writePair(root, 'queued', base('r', 'R.', { needs: ['out'] }), 'Words of R.\n')
  ok(k.run('queuedir', ['sync']))
  return k
}
const fold = (k, ...ids) => k.run('queuedir', ['fold', 'tools', 'M', 'The fold.', ...ids])

test('a fold of two items is one pair with both texts, the earliest time and the outside need', (t) => {
  const k = world(t)
  ok(fold(k, 'p1', 'p2'))
  const got = json(k, 'tools', 'the-fold.json')
  assert.deepEqual(got.content, ['items/p1.md', 'items/p2.md'])
  assert.deepEqual(got.confirmed, ['yes one', 'yes two'])
  assert.equal(got.queued, '2026-11-08 09:00')
  assert.equal(got.pinned, true)
  assert.equal(got.size, 'M')
  assert.deepEqual(got.needs, ['out'], 'the need on a part is dropped, the outside need kept')
  assert.ok(!existsSync(join(k.tools, 'queue', 'tools', 'p1.json')) && !existsSync(join(k.tools, 'queue', 'tools', 'p2.json')))
  assert.equal(k.read(k.tools, 'queue', 'items', 'p2.md'), 'Words two.\n')
  assert.deepEqual(json(k, 'tools', 'q.json').needs, ['the-fold'], 'a need on a part now names the fold')
  assert.deepEqual(json(k, 'tools', 'r.json').needs, ['out'])
  assert.match(k.log(), /folded 2 items into The fold\./)
  assert.match(git(join(k.tools, 'queue'), 'log', '-1', '--format=%s'), /^fold: The fold\. \(2 parts\)$/)
})

test('a building part refuses the fold, and so does a missing one', (t) => {
  const k = world(t)
  appendFileSync(join(k.tools, 'state', 'queue.log'), '2026-11-08 13:00 [tools] start: Part two.\n')
  const refused = fold(k, 'p1', 'p2')
  assert.equal(refused.status, 1)
  assert.match(refused.stderr, /building now/)
  assert.ok(existsSync(join(k.tools, 'queue', 'tools', 'p1.json')), 'nothing changed')
  assert.equal(fold(k, 'p1', 'nowhere').status, 1)
})

test('a fold under the title of a fold there gets its own id, and an item named twice is refused', (t) => {
  const k = world(t)
  ok(fold(k, 'p1', 'p2'))
  ok(k.run('queuedir', ['fold', 'tools', 'M', 'The fold.', 'the-fold', 'q']))
  assert.deepEqual(json(k, 'tools', 'the-fold-2.json').content, ['items/p1.md', 'items/p2.md', 'items/q.md'], 'the new fold keeps every text')
  assert.ok(!existsSync(join(k.tools, 'queue', 'tools', 'the-fold.json')), 'the old fold was its part\x27s item')
  assert.equal(fold(k, 'r', 'r').status, 1)
  assert.ok(existsSync(join(k.tools, 'queue', 'tools', 'r.json')), 'nothing changed')
})
