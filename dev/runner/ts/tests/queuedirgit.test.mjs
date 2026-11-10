// The queue as a folder of item files on a branch of its own (runner/ts/queuedir.mjs; dev/queue, branch `queue`): the
// branch is made empty and pushed, main never moves, two Macs adding at once both land, a finished item moves to
// done/<lane>/ with its line. Made-up clones with a bare origin (queuekit.mjs). Run:
//   node --test runner/ts/tests/queuedirgit.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { test } from 'node:test'
import { writePair } from '../item.mjs'
import { git, item, queueClone } from './queuekit.mjs'

const ok = (ran) => assert.equal(ran.status, 0, ran.stderr)
const last = (k) => git(k.origin, 'log', '-1', '--format=%s', 'queue')
// A file as the newest done commit has it: the shipped commit after it took the item's files off the disk
const showDone = (k, rel) => git(k.origin, 'show', `${git(k.origin, 'log', '-1', '--format=%H', '--grep=^done: ', 'queue')}:${rel}`)
const atDone = (k, rel) => JSON.parse(showDone(k, rel))

test('two adds from two clones both land by a rebase, and main never moves', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const other = k.secondClone()
  k.run('queuedir', ['ensure'], other)
  const before = git(k.origin, 'rev-parse', 'main')
  k.add('from-a', item('From A.'))
  k.add('from-b', item('From B.'), other)           // its branch is behind: the push loses, the rebase goes
  assert.deepEqual(k.onOrigin(), ['from-a.json', 'from-b.json'])
  k.run('queuedir', ['sync'])
  assert.deepEqual(k.folder(), ['from-a.json', 'from-b.json'])   // the first clone has the second's file now
  assert.equal(git(k.origin, 'rev-parse', 'main'), before)
})

const json = (k, ...rel) => JSON.parse(k.read(k.tools, 'queue', ...rel))

test('the same title and text are parked once; another text of the same name gets a number', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  assert.equal(k.node("console.log([q.keepParked('app', 'x', '**X.** a\\n', 'cut: one'), q.keepParked('app', 'x', '**X.** a', 'cut: two'), " +
    "q.keepParked('app', 'x', '**X.** b', 'cut: three')].join(' '))"), 'x x x-2')
  assert.equal(json(k, 'parked', 'app', 'x.json').cut.why, 'one')
  assert.equal(json(k, 'parked', 'app', 'x-2.json').cut.why, 'three')
  // a park is never swallowed by an older cut copy: the copy took the id y-2
  k.node("q.add('app', 'y', '**Y.** a'); q.keepParked('app', 'y', '**Y.** a', 'cut: old')")
  ok(k.run('queuedir', ['park', 'app', 'y', 'build failed']))
  assert.equal(json(k, 'parked', 'app', 'y.json').parked.why, 'build failed')
  assert.equal(json(k, 'parked', 'app', 'y-2.json').cut.why, 'old')
})

test('a name taken gets a number', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('same', item('Same.'))
  k.add('same', item('Same, but another.'))
  assert.deepEqual(k.folder(), ['same-2.json', 'same.json'])
})

test('find prefers the whole title, so a fold drops the part and not the merged item', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('docs-sweep', item('Docs sweep: README.md.'))
  k.add('docs-sweep', item('Docs sweep: specs/x.md.'))
  k.add('docs-sweep', item('Docs sweep: README.md, specs/x.md.'))   // docs-sweep-3: sorts before docs-sweep.item
  ok(k.run('queuedir', ['drop', 'tools', 'Docs sweep: README.md.', 'folded']))
  assert.deepEqual(k.folder(), ['docs-sweep-2.json', 'docs-sweep-3.json'])
})

test('an item of the same name shipped twice keeps each done commit; shippedShas names both', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  for (const sha of ['aaa1111', 'bbb2222']) {
    k.add('docs-sweep', item('Docs sweep.'))
    ok(k.run('queuedir', ['done', 'tools', 'docs-sweep', sha]))
  }
  assert.equal(k.node("console.log(JSON.stringify(q.shippedShas('tools', 'Docs sweep.').sort()))"), '["aaa1111","bbb2222"]')
  assert.equal(atDone(k, 'done/tools/docs-sweep.json').done.sha, 'bbb2222')
})

test('with no queue worktree, git is never run in the clone around it', (t) => {
  const k = queueClone(t)
  mkdirSync(join(k.tools, 'queue', 'tools'), { recursive: true })   // a plain folder where the worktree should be
  writeFileSync(join(k.clone, 'dirty.txt'), 'not for the queue')
  git(k.clone, 'add', 'dirty.txt')
  const before = git(k.clone, 'rev-parse', 'main')
  assert.equal(k.node("console.log(q.save('x'))"), 'false')
  assert.equal(git(k.clone, 'rev-parse', 'main'), before)   // nothing committed on main
})

test('an item is written whole in one step, and a half-made file is no item', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('whole', item('Whole.'))
  const folder = join(k.tools, 'queue', 'tools')
  writeFileSync(join(folder, '.half.item.tmp'), '**Half')
  assert.deepEqual(readdirSync(folder).sort(), ['.half.item.tmp', 'whole.json'])
  assert.equal(k.node("console.log(JSON.stringify(q.items('tools').map((i) => i.name)))"), '["whole"]')
})

test('a push that cannot go is said in queue.log three times, and the commit stays', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  git(k.clone, 'remote', 'set-url', 'origin', join(k.tmp, 'nowhere.git'))
  k.add('lonely', item('Lonely.'))
  assert.equal(k.log().split('queue folder: pull failed').length - 1, 3)
  assert.equal(git(join(k.tools, 'queue'), 'log', '-1', '--format=%s'), 'added: lonely')
})

test('a git call that hangs ends after the timeout with one queue.log line, and the lock is free', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const bin = join(k.tools, 'fakebin')               // a git that never answers a push
  mkdirSync(bin, { recursive: true })
  const real = spawnSync('which', ['git'], { encoding: 'utf8' }).stdout.trim()
  writeFileSync(join(bin, 'git'), `#!/bin/bash\ncase " $* " in *" push "*) exec sleep 30;; esac\nexec ${real} "$@"\n`, { mode: 0o755 })
  const env = `process.env.QUEUE_GIT = ${JSON.stringify(join(bin, 'git'))}; process.env.QUEUE_GIT_TIMEOUT_MS = '500'`
  const began = Date.now()
  const out = k.node(`${env}\nconst r = q.git(['push', 'origin', 'queue'])\nq.locked(() => {})\nconsole.log(r.status)`)
  assert.notEqual(out, '0')
  assert.ok(Date.now() - began < 10000)
  const log = readFileSync(join(k.tools, 'state', 'queue.log'), 'utf8')
  assert.equal(log.split('\n').filter((l) => l.includes('queue git timed out: push origin queue')).length, 1)
})

test('itemsIn reads a pair as its .item twin; a bad .json is skipped and named once in queue.log', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const root = join(k.tools, 'queue')
  mkdirSync(join(root, 'tools'), { recursive: true })
  mkdirSync(join(root, 'items'), { recursive: true })
  writeFileSync(join(root, 'tools', 'a.item'), '**Same title.** *(M · behaviour)*\nQueued: 2026-10-27 12:00\nBody.\n')
  const b = { id: 'b', title: 'Same title.', size: 'M', kind: 'behaviour', lane: 'tools', content: ['items/b.md'], queued: '2026-10-27 12:00' }
  writeFileSync(join(root, 'tools', 'b.json'), JSON.stringify(b))
  writeFileSync(join(root, 'items', 'b.md'), 'Body.\n')
  writeFileSync(join(root, 'tools', 'c.json'), '{"id":"c"}')
  const items = new URL('../../../devboard/hooks/reader/items.ts', import.meta.url).href
  const out = JSON.parse(k.node(`const { inboxItem } = await import(${JSON.stringify(items)})
    const read = () => q.itemsIn(q.ROOT + '/tools').map((i) => [i.name, q.titleOf(i.text), inboxItem(i.text)?.size, inboxItem(i.text)?.kind])
    read()
    console.log(JSON.stringify(read()))`))
  assert.deepEqual(out, [['a', 'Same title.', 'M', 'behaviour'], ['b', 'Same title.', 'M', 'behaviour']])
  const said = k.log().split('\n').filter((l) => l.includes('tools/c.json'))
  assert.equal(said.length, 1, k.log())
})

// A pair (<id>.json + items/<id>.md) written by hand into the queue folder and committed by a sync
function pair(k, id, title, extra = {}, sync = true) {
  const root = join(k.tools, 'queue')
  writePair(root, 'queued', { id, title, size: 'S', kind: 'bug', lane: 'tools', content: [`items/${id}.md`],
    confirmed: [], waits: [], needs: [], steps: [], ...extra }, `Words of ${title}\n`)
  if (sync) ok(k.run('queuedir', ['sync']))
}
const onBranch = (k) => git(k.origin, 'ls-tree', '-r', '--name-only', 'queue').split('\n')
const pairClone = (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  return k
}

test('add writes a pair; an id taken in any lane or state gets -2', (t) => {
  const k = pairClone(t)
  assert.equal(k.node("console.log(q.add('app', 'x', '**X.** *(M · feature)* Words.\\nQueued: 2026-10-27 12:00'))"), 'x')
  const got = json(k, 'app', 'x.json')
  assert.deepEqual([got.title, got.size, got.kind, got.queued, got.content], ['X.', 'M', 'feature', '2026-10-27 12:00', ['items/x.md']])
  assert.equal(k.read(k.tools, 'queue', 'items', 'x.md'), 'Words.\n')
  assert.equal(k.node("console.log(q.add('bugs', 'x', '**X again.** *(S · bug)* More.'))"), 'x-2')   // taken in another lane
  ok(k.run('queuedir', ['park', 'app', 'x', 'why']))
  assert.equal(k.node("console.log(q.add('app', 'x', '**X third.** *(S · bug)* More.'))"), 'x-3')   // taken by a parked one
  assert.equal(k.node("console.log(q.add('tools', 'z', '**Z.** *(S · bug)* Words.\\nPlaced: last'))"), 'z')
  assert.deepEqual(k.folder('later/tools'), ['z.json'])                                              // Placed last waits in later/
  assert.equal(k.node("console.log(q.add('tools', 'w', '**W.** *(S · weird)* Words.'))"), 'w')       // any one-word kind is written
  assert.equal(json(k, 'tools', 'w.json').kind, 'weird')
  assert.ok(JSON.parse(k.node("console.log(JSON.stringify(q.add('tools', 'v', 'words, no bold title')))")).refused.includes('no bold title'))
  assert.ok(!existsSync(join(k.tools, 'queue', 'items', 'v.md')))                                   // refused: nothing written
})

test('a new id keeps clear of an old .item waiting for the conversion; a cut with a pin is parked once', (t) => {
  const k = pairClone(t)
  mkdirSync(join(k.tools, 'queue', 'tools'), { recursive: true })
  writeFileSync(join(k.tools, 'queue', 'tools', 'foo.item'), item('Foo.'))
  assert.equal(k.node("console.log(q.add('app', 'foo', '**Another.** *(S · bug)* Words.'))"), 'foo-2')
  pair(k, 'base', 'Base item.')
  const text = '**Pinned one.** *(S · bug)* Words.\nPinned: after "Base item."'
  const again = `console.log([q.keepParked('tools', 'p', ${JSON.stringify(text)}, 'cut: x'), q.keepParked('tools', 'p', ${JSON.stringify(text)}, 'cut: x')].join(' '))`
  assert.equal(k.node(again), 'p p')
})

test("a shipped or parked item's plan file goes; dropOldPlans removes the plans of no queued item", (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  for (const [id, title] of [['one', 'One thing.'], ['two', 'Two things.'], ['three', 'Three things.']]) k.add(id, item(title))
  const plans = join(k.tools, 'state', 'plans')
  mkdirSync(plans, { recursive: true })
  for (const name of ['tools-one-thing', 'tools-two-things', 'tools-three-things', 'tools-no-such-item']) writeFileSync(join(plans, name + '.md'), 'plan')
  ok(k.run('queuedir', ['done', 'tools', 'One thing.', 'abc1234']))
  ok(k.run('queuedir', ['park', 'tools', 'Two things.', 'why']))
  assert.deepEqual(readdirSync(plans).sort(), ['tools-no-such-item.md', 'tools-three-things.md'])
  assert.equal(k.node('console.log(q.dropOldPlans())'), '1')
  assert.deepEqual(readdirSync(plans), ['tools-three-things.md'])
})

