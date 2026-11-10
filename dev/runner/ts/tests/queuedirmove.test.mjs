// queuedir move (an item to another lane, every field kept) and replace (keeps the queued time the new text lacks).
// Made-up clones (queuekit.mjs). Run: node --test runner/ts/tests/queuedirmove.test.mjs
import assert from 'node:assert/strict'
import { join } from 'node:path'
import { test } from 'node:test'
import { writePair } from '../item.mjs'
import { queueClone } from './queuekit.mjs'

const ok = (ran) => assert.equal(ran.status, 0, ran.stderr)
const json = (k, ...rel) => JSON.parse(k.read(k.tools, 'queue', ...rel))

function clone(t) {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const root = join(k.tools, 'queue')
  writePair(root, 'queued', { id: 'one', title: 'One.', size: 'S', kind: 'behaviour', lane: 'refactor', content: ['items/one.md'],
    confirmed: ['yes'], waits: [], needs: ['other'], queued: '2026-11-08 18:36', steps: [] }, '**One.** *(S · behaviour)*\n')
  ok(k.run('queuedir', ['sync']))
  return k
}

test('replace with a text that has no Queued line keeps the item\'s queued time', (t) => {
  const k = clone(t)
  const text = k.write('new.txt', '**One.** *(S · behaviour)*\nNew words.\n')
  ok(k.run('queuedir', ['replace', 'refactor', 'one', text]))
  assert.equal(json(k, 'refactor', 'one.json').queued, '2026-11-08 18:36')
})

test('replace with a text that gives a Queued line sets it', (t) => {
  const k = clone(t)
  const text = k.write('new.txt', '**One.** *(S · behaviour)*\nNew words.\nQueued: 2026-11-09 09:15.\n')
  ok(k.run('queuedir', ['replace', 'refactor', 'one', text]))
  assert.equal(json(k, 'refactor', 'one.json').queued, '2026-11-09 09:15')
})
