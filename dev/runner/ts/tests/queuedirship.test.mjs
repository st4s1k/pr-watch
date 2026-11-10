// queuedir done: the shipped item leaves the disk (git keeps it in its done commit), the items that waited for it are freed,
// a VIP's mark goes into its done file. Made-up clones (queuekit.mjs). Run: node --test runner/ts/tests/queuedirship.test.mjs
import assert from 'node:assert/strict'
import { existsSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { writePair } from '../item.mjs'
import { git, queueClone } from './queuekit.mjs'

const ok = (ran) => assert.equal(ran.status, 0, ran.stderr)
const json = (k, ...rel) => ({ needs: [], ...JSON.parse(k.read(k.tools, 'queue', ...rel)) })   // an empty list is left out of the file
const base = (id, title, extra = {}) => ({ id, title, size: 'S', kind: 'behaviour', lane: 'tools', content: [`items/${id}.md`], confirmed: [], waits: [],
  needs: [], queued: '2026-11-08 10:00', steps: [], ...extra })

// Tools items: a (to ship), b (needs a and its part 2), c (parked, needs a), d (later, needs a), e (needs a and x), f (a typo)
function world(t) {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const root = join(k.tools, 'queue')
  writePair(root, 'queued', base('a', 'A.'), 'Words of A.\n')
  writePair(root, 'queued', base('b', 'B.', { needs: ['a', 'a#2'] }), 'Words of B.\n')
  writePair(root, 'parked', base('c', 'C.', { needs: ['a'], parked: { at: '2026-11-08 11:00', why: 'waits' } }), 'Words of C.\n')
  writePair(root, 'later', base('d', 'D.', { needs: ['a'], valuable: 'later' }), 'Words of D.\n')
  writePair(root, 'queued', base('e', 'E.', { needs: ['a', 'x'] }), 'Words of E.\n')
  writePair(root, 'queued', base('f', 'F.', { needs: ['typo'] }), 'Words of F.\n')
  ok(k.run('queuedir', ['sync']))
  return k
}
const doneCommit = (k) => git(join(k.tools, 'queue'), 'log', '--format=%H %s').split('\n').find((l) => / done: A\./.test(l)).split(' ')[0]

test('a shipped item frees the items that waited for it, and its files leave the disk', (t) => {
  const k = world(t)
  ok(k.run('queuedir', ['done', 'tools', 'a', 'abc1234']))
  assert.deepEqual(json(k, 'tools', 'b.json').needs, [])
  assert.deepEqual(json(k, 'tools', 'e.json').needs, ['x'])
  assert.deepEqual(json(k, 'tools', 'f.json').needs, ['typo'])
  assert.ok(existsSync(join(k.tools, 'queue', 'tools', 'c.json')), 'the parked item is queued')
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked', 'tools', 'c.json')))
  assert.ok(existsSync(join(k.tools, 'queue', 'tools', 'd.json')), 'the later item is queued')
  assert.deepEqual(json(k, 'tools', 'c.json').needs, [])
  assert.match(k.log(), /waits for A\. done/)
  assert.ok(!existsSync(join(k.tools, 'queue', 'done', 'tools', 'a.json')))
  assert.ok(!existsSync(join(k.tools, 'queue', 'items', 'a.md')))
  assert.match(git(join(k.tools, 'queue'), 'log', '-1', '--format=%s'), /^shipped: A\. · 2 back in the queue$/)
  const kept = JSON.parse(git(join(k.tools, 'queue'), 'show', `${doneCommit(k)}:done/tools/a.json`))
  assert.deepEqual(kept.done, { sha: 'abc1234' })
  assert.equal(kept.vip, undefined)
})

test("a VIP's done file says so and its mark goes; shippedShas names the sha", (t) => {
  const k = world(t)
  writeFileSync(join(k.tools, 'state', 'vip-tools.json'), JSON.stringify([{ item: 'a', title: 'A.', who: 'you', at: '2026-11-08T10:00:00' }]))
  ok(k.run('queuedir', ['done', 'tools', 'a', 'abc1234']))
  const kept = JSON.parse(git(join(k.tools, 'queue'), 'show', `${doneCommit(k)}:done/tools/a.json`))
  assert.equal(kept.vip, true)
  assert.ok(!existsSync(join(k.tools, 'state', 'vip-tools.json')), 'the mark is gone')
  assert.equal(k.node("console.log(JSON.stringify(q.shippedShas('tools', 'A')))"), '["abc1234"]')   // the full stop does not matter
  assert.equal(k.node("console.log(JSON.stringify(q.shippedShas('tools', 'Nothing.')))"), '[]')
})

test('a text file another item lists stays when the item that listed it ships', (t) => {
  const k = world(t)
  const root = join(k.tools, 'queue')
  writePair(root, 'queued', base('g', 'G.', { content: ['items/a.md', 'items/g.md'] }), 'Words of A.\n')
  writeFileSync(join(root, 'items', 'g.md'), 'More.\n')
  ok(k.run('queuedir', ['sync']))
  ok(k.run('queuedir', ['done', 'tools', 'a', 'abc1234']))
  assert.ok(existsSync(join(root, 'items', 'a.md')))
})
