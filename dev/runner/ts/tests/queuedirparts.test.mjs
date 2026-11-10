// A fold's parts by queuedir (runner/ts/queuedir.mjs): replace writes the first part's own file, replace-part rewrites one
// part's text, drop-part takes one out, all three refuse an item its lane builds now, and replace and replace-part reach
// done items. Made-up clones (queuekit.mjs). Run: node --test runner/ts/tests/queuedirparts.test.mjs
import assert from 'node:assert/strict'
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { writePair } from '../item.mjs'
import { git, queueClone } from './queuekit.mjs'

const ok = (ran) => assert.equal(ran.status, 0, ran.stderr)
const last = (k) => git(k.origin, 'log', '-1', '--format=%s', 'queue')
const json = (k, ...rel) => JSON.parse(k.read(k.tools, 'queue', ...rel))
const md = (k, name) => k.read(k.tools, 'queue', 'items', name)
const PARTS = ['items/first-part.md', 'items/second-part.md', 'items/third-part.md']

// A fold "Fold title." whose first text file is not named after its id
function fold(t) {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const root = join(k.tools, 'queue')
  writePair(root, 'queued', { id: 'fold', title: 'Fold title.', size: 'M', kind: 'behaviour', lane: 'tools', content: PARTS,
    confirmed: [], waits: [], needs: [], steps: [] }, 'First words.\n')
  PARTS.slice(1).forEach((p, i) => writeFileSync(join(root, p), `${['Second', 'Third'][i]} words.\n`))
  ok(k.run('queuedir', ['sync']))
  return k
}
const built = (k) => appendFileSync(join(k.tools, 'state', 'queue.log'), '2026-11-08 10:00 [tools] start: Fold title.\n')

test('replace on a fold writes the first part\'s own file and keeps every part listed', (t) => {
  const k = fold(t)
  const text = k.write('new.item', '**Fold title.** *(M · behaviour)* New first words.\n')
  ok(k.run('queuedir', ['replace', 'tools', 'fold', text]))
  assert.deepEqual(json(k, 'tools', 'fold.json').content, PARTS)
  assert.equal(md(k, 'first-part.md'), 'New first words.\n')
  assert.ok(!existsSync(join(k.tools, 'queue', 'items', 'fold.md')), 'no items/<fold id>.md')
  assert.equal(md(k, 'second-part.md'), 'Second words.\n')
})

test('replace-part rewrites one listed part and no other', (t) => {
  const k = fold(t)
  const text = k.write('part.md', 'Third, corrected.\n')
  ok(k.run('queuedir', ['replace-part', 'tools', 'fold', 'third-part.md', text]))
  assert.equal(md(k, 'third-part.md'), 'Third, corrected.\n')
  assert.equal(md(k, 'first-part.md'), 'First words.\n')
  assert.deepEqual(json(k, 'tools', 'fold.json').content, PARTS)
  const stray = k.run('queuedir', ['replace-part', 'tools', 'fold', 'nowhere.md', text])
  assert.equal(stray.status, 1)
  assert.match(stray.stderr, /nowhere\.md/)
})

test('drop-part takes a part out of content and removes its file; the last part is refused', (t) => {
  const k = fold(t)
  ok(k.run('queuedir', ['drop-part', 'tools', 'fold', 'second-part.md', 'shipped as abc1234']))
  assert.deepEqual(json(k, 'tools', 'fold.json').content, [PARTS[0], PARTS[2]])
  assert.ok(!existsSync(join(k.tools, 'queue', PARTS[1])))
  assert.match(last(k), /^part dropped: Fold title\./)
  ok(k.run('queuedir', ['drop-part', 'tools', 'fold', 'third-part.md', 'built']))
  const before = git(k.origin, 'rev-parse', 'queue')
  const sole = k.run('queuedir', ['drop-part', 'tools', 'fold', 'first-part.md', 'x'])
  assert.equal(sole.status, 1)
  assert.match(sole.stderr, /last part/)
  assert.equal(git(k.origin, 'rev-parse', 'queue'), before)
})

test('replace, replace-part and drop-part refuse an item its lane builds now; the runner\'s own replace goes', (t) => {
  const k = fold(t)
  built(k)
  const before = git(k.origin, 'rev-parse', 'queue')
  const text = k.write('new.item', '**Fold title.** *(M · behaviour)* New first words.\n')
  for (const args of [['replace', 'tools', 'fold', text], ['replace-part', 'tools', 'fold', 'third-part.md', text],
    ['drop-part', 'tools', 'fold', 'third-part.md', 'x']]) {
    const ran = k.run('queuedir', args)
    assert.equal(ran.status, 1, args[0])
    assert.match(ran.stderr, /building now/, args[0])
  }
  assert.equal(git(k.origin, 'rev-parse', 'queue'), before)
  ok(k.run('queuedir', ['replace', 'tools', 'fold', text], k.tools, { QUEUE_BY: 'the runner' }))   // the runner marks its part built
  assert.equal(md(k, 'first-part.md'), 'New first words.\n')
})

test('replace and replace-part reach a done item and keep its done mark', (t) => {
  const k = fold(t)
  const queued = join(k.tools, 'queue', 'tools', 'fold.json')   // done, its record still on the disk: the verb takes it off at once
  mkdirSync(join(k.tools, 'queue', 'done', 'tools'), { recursive: true })
  writeFileSync(join(k.tools, 'queue', 'done', 'tools', 'fold.json'), JSON.stringify({ ...JSON.parse(readFileSync(queued, 'utf8')), done: { sha: 'abc1234' } }))
  rmSync(queued)
  k.node("q.save('done: Fold title. (abc1234)')")
  const text = k.write('new.item', '**Fold title.** *(M · behaviour)* Confirmed: the dev chat, 2026-11-08: fixed.\nWords.\n')
  ok(k.run('queuedir', ['replace', 'tools', 'fold', text]))
  const got = json(k, 'done', 'tools', 'fold.json')
  assert.deepEqual([got.done, got.content], [{ sha: 'abc1234' }, PARTS])
  const part = k.write('part.md', 'Second, fixed.\n')
  ok(k.run('queuedir', ['replace-part', 'tools', 'fold', 'second-part.md', part]))
  assert.equal(md(k, 'second-part.md'), 'Second, fixed.\n')
})

test('a part need above the total or on an item with no parts is refused', (t) => {
  const k = fold(t)
  const root = join(k.tools, 'queue')
  const pair = (id, md) => writePair(root, 'queued', { id, title: `Item ${id}.`, size: 'S', kind: 'feature', lane: 'tools',
    content: [`items/${id}.md`], confirmed: [], waits: [], needs: [], steps: [] }, md)
  pair('eight', 'Built in 8 parts\nPart 1 built 2026-11-07: one\n')
  pair('plain', 'Just words.\n')
  const text = (n, need) => `**Waits ${n}.** *(S · feature)* Why.\nNeeds: item ${need} done\n`
  const add = (n, need) => JSON.parse(k.node(`console.log(JSON.stringify(q.add('tools', 'w${n}', ${JSON.stringify(text(n, need))})))`))
  assert.match(add(1, 'eight#9').refused, /needs eight#9: eight has 8 parts/)
  assert.match(add(2, 'plain#2').refused, /needs plain#2: plain has no parts/)
  assert.match(add(3, 'fold#4').refused, /needs fold#4: fold has 3 parts/)
  assert.equal(add(4, 'eight#8'), 'w4')
  assert.equal(add(5, 'fold#3'), 'w5', 'a fold has its part files for parts')
  assert.equal(add(6, 'nowhere#3'), 'w6', 'an item that is not there is kept as written')
  const file = k.write('plain.item', text(7, 'plain#2'))
  const ran = k.run('queuedir', ['replace', 'tools', 'plain', file])
  assert.notEqual(ran.status, 0)
  assert.match(ran.stderr, /needs plain#2: plain has no parts/)
})
