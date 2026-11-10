// The queue as a folder of item files on a branch of its own (runner/ts/queuedir.mjs; dev/queue, branch `queue`): the
// branch is made empty and pushed, main never moves, two Macs adding at once both land, a finished item moves to
// done/<lane>/ with its line. Made-up clones with a bare origin (queuekit.mjs). Run:
//   node --test runner/ts/tests/queuedirgit.test.mjs
import assert from 'node:assert/strict'
import { appendFileSync, chmodSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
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

test('replace commits on the branch with the words given', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('one', item('One thing.'))
  const fresh = k.write('new.item', item('One thing, new title.'))
  ok(k.run('queuedir', ['replace', 'tools', 'one.item', fresh]))
  assert.equal(last(k), 'part: One thing.')
  assert.deepEqual(k.folder(), ['one.json'])
  assert.equal(json(k, 'tools', 'one.json').title, 'One thing, new title.')
})

test('replace with a sha saves "part: <title> (<sha>)", which Tools Done lists', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('one', item('One thing.'))
  const fresh = k.write('new.item', item('One thing, new title.'))
  ok(k.run('queuedir', ['replace', 'tools', 'one.item', fresh, 'abc1234']))
  assert.equal(last(k), 'part: One thing. (abc1234)')
  assert.deepEqual(k.folder(), ['one.json'])
})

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

test('sync converts the .item files into pairs in one queue commit, and says each unmapped line once', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  mkdirSync(join(k.tools, 'queue', 'tools'), { recursive: true })
  mkdirSync(join(k.tools, 'queue', 'parked', 'app'), { recursive: true })
  writeFileSync(join(k.tools, 'queue', 'tools', 'by-hand.item'), item('By hand.', 'S', 'bug', 'Done: soon\n'))
  writeFileSync(join(k.tools, 'queue', 'tools', 'no-tag.item'), '**No tag.** Words.\n')
  writeFileSync(join(k.tools, 'queue', 'parked', 'app', 'old.item'), item('Old.') + 'Parked: 2026-10-26 10:00 · a question\n')
  ok(k.run('queuedir', ['sync']))
  assert.equal(last(k), 'queue: every item as <id>.json + items/<id>.md (3)')
  assert.deepEqual(git(k.origin, 'ls-tree', '-r', '--name-only', 'queue').split('\n'),
    ['items/by-hand.md', 'items/no-tag.md', 'items/old.md', 'parked/app/old.json', 'tools/by-hand.json', 'tools/no-tag.json'])
  assert.equal(json(k, 'tools', 'no-tag.json').kind, 'behaviour')
  assert.equal(json(k, 'parked', 'app', 'old.json').parked.why, 'a question')
  assert.ok(k.read(k.tools, 'queue', 'items', 'by-hand.md').includes('Done: soon'))   // a line it cannot map stays in the .md
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'tools')), ['by-hand.json', 'no-tag.json'])
  assert.equal(git(k.clone, 'rev-list', '--count', 'queue'), git(k.origin, 'rev-list', '--count', 'queue'))
  ok(k.run('queuedir', ['sync']))                   // again: nothing to convert, nothing new committed
  assert.equal(last(k), 'queue: every item as <id>.json + items/<id>.md (3)')
  const said = k.log().split('\n').filter((l) => l.includes('cannot map'))
  assert.equal(said.length, 1, k.log())
  assert.ok(said[0].includes('by-hand: cannot map the line "Done: soon"'), said[0])
})

test('sync with a file that cannot be converted keeps every .item, commits nothing and says it once for Errors', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const before = git(k.origin, 'rev-parse', 'queue')
  mkdirSync(join(k.tools, 'queue', 'tools'), { recursive: true })
  writeFileSync(join(k.tools, 'queue', 'tools', 'fine.item'), item('Fine.'))
  writeFileSync(join(k.tools, 'queue', 'tools', 'big.item'), 'no bold title here\n')
  ok(k.run('queuedir', ['sync']))
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'tools')), ['big.item', 'fine.item'])
  assert.ok(!existsSync(join(k.tools, 'queue', 'items')) || readdirSync(join(k.tools, 'queue', 'items')).length === 0)
  assert.equal(git(k.origin, 'rev-parse', 'queue'), before)
  const said = k.log().split('\n').filter((l) => / {3}not queued: queue conversion: /.test(l))
  assert.equal(said.length, 1, k.log())
  assert.ok(said[0].includes('big: no bold title') && said[0].endsWith('the .item files stay'), said[0])
})

test('sync with an orphan .md writes one not-queued line and commits nothing by hand', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  const before = git(k.origin, 'rev-parse', 'queue')
  writeFileSync(join(k.tools, 'queue', 'items', 'stray.md'), 'No item names me.\n')
  ok(k.run('queuedir', ['sync']))
  assert.equal(git(k.origin, 'rev-parse', 'queue'), before)
  assert.ok(!git(k.origin, 'ls-tree', '-r', '--name-only', 'queue').includes('stray'))
  const lines = k.log().split('\n')
  assert.equal(lines.filter((l) => l.includes('queue folder: items/stray.md: no item names it')).length, 1, k.log())
  assert.equal(lines.filter((l) => / {3}not queued: queue check: items\/stray\.md/.test(l)).length, 1, k.log())
  ok(k.run('queuedir', ['sync']))                   // another process: the Errors row is not said again
  assert.equal(k.log().split('\n').filter((l) => / {3}not queued: queue check: items\/stray\.md/.test(l)).length, 1, k.log())
})

// A hand-written pair whose JSON is <rec> (merged over a good one), written raw: no check on the way in
function rawPair(k, where, id, rec) {
  const root = join(k.tools, 'queue')
  mkdirSync(join(root, where), { recursive: true })
  mkdirSync(join(root, 'items'), { recursive: true })
  const good = { id, title: `Title of ${id}.`, size: 'S', kind: 'bug', lane: 'tools', content: [`items/${id}.md`] }
  writeFileSync(join(root, where, `${id}.json`), JSON.stringify({ ...good, ...rec }, null, 2) + '\n')
  writeFileSync(join(root, 'items', `${id}.md`), `Words of ${id}\n`)
}

test('sync commits the good hand-written files and leaves one refused file out, with one error record for it', (t) => {
  const k = pairClone(t)
  rawPair(k, 'tools', 'good', {})
  rawPair(k, 'tools', 'bad', { size: 'XXL' })
  ok(k.run('queuedir', ['sync']))
  assert.deepEqual(onBranch(k), ['items/good.md', 'tools/good.json'])
  assert.match(last(k), /^queue: added by hand: good\.md, good\.json$/)
  assert.ok(existsSync(join(k.tools, 'queue', 'tools', 'bad.json')))          // left where it is, for its writer
  const rows = k.log().split('\n').filter((l) => / {3}not queued: queue check: tools\/bad\.json/.test(l))
  assert.equal(rows.length, 1, k.log())
  ok(k.run('queuedir', ['sync']))                   // again: nothing new committed, no second row
  assert.deepEqual(onBranch(k), ['items/good.md', 'tools/good.json'])
  assert.equal(k.log().split('\n').filter((l) => / {3}not queued: queue check: tools\/bad\.json/.test(l)).length, 1, k.log())
})

test('sync takes the lane from the folder when the lane field is the only wrong one', (t) => {
  const k = pairClone(t)
  rawPair(k, 'tools', 'plain', { lane: 'app' })
  rawPair(k, 'later/tools', 'kept', { lane: 'bugs' })
  ok(k.run('queuedir', ['sync']))
  assert.deepEqual(onBranch(k), ['items/kept.md', 'items/plain.md', 'later/tools/kept.json', 'tools/plain.json'])
  assert.equal(json(k, 'tools', 'plain.json').lane, 'tools')
  assert.equal(json(k, 'later', 'tools', 'kept.json').lane, 'tools')
  assert.ok(!k.log().includes('not queued'), k.log())
})

test('sync does not take the lane from the folder when another field is wrong too', (t) => {
  const k = pairClone(t)
  rawPair(k, 'tools', 'both', { lane: 'app', size: 'XXL' })
  ok(k.run('queuedir', ['sync']))
  assert.deepEqual(onBranch(k), [''])
  assert.match(k.log(), / {3}not queued: queue check: tools\/both\.json/)
})

test('sync never removes the .md of a committed JSON that is refused', (t) => {
  const k = pairClone(t)
  rawPair(k, 'tools', 'bad', { size: 'XXL' })
  git(join(k.tools, 'queue'), 'add', '-A')
  git(join(k.tools, 'queue'), 'commit', '-q', '-m', 'by hand')
  ok(k.run('queuedir', ['sync']))
  assert.ok(existsSync(join(k.tools, 'queue', 'items', 'bad.md')))
  assert.ok(git(k.origin, 'ls-tree', '-r', '--name-only', 'queue').includes('items/bad.md'))
  assert.ok(!/no items\/ file/.test(git(k.origin, 'log', '-1', '--format=%s', 'queue')))
})

test('sync removes a committed .md no item names, so queue-add is not blocked', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  writeFileSync(join(k.tools, 'queue', 'items', 'stray.md'), 'No item names me.\n')
  git(join(k.tools, 'queue'), 'add', '-A')
  git(join(k.tools, 'queue'), 'commit', '-q', '-m', 'by hand')
  ok(k.run('queuedir', ['sync']))
  assert.ok(!existsSync(join(k.tools, 'queue', 'items', 'stray.md')))
  assert.ok(!git(k.origin, 'ls-tree', '-r', '--name-only', 'queue').includes('stray'))
  assert.ok(git(k.origin, 'ls-tree', '-r', '--name-only', 'queue').includes('one'))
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

test('parkinbox moves an inbox file to parked/<lane>/ with the Parked line, committed on the queue branch', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  mkdirSync(join(k.tools, 'inbox', 'bugs'), { recursive: true })
  writeFileSync(join(k.tools, 'inbox', '01-a-feature.item'), '**A feature.** *(S · feature)* Words.\n')
  writeFileSync(join(k.tools, 'inbox', 'bugs', '01-a-bug.item'), '**A bug.** *(S · bug)* Words.\n')
  ok(k.run('queuedir', ['parkinbox', 'A feature.', 'parked by you']))
  ok(k.run('queuedir', ['parkinbox', 'A bug.', 'parked by you']))
  assert.deepEqual(readdirSync(join(k.tools, 'inbox')).filter((n) => n.endsWith('.item')), [])
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'parked', 'app')), ['a-feature.json'])
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'parked', 'bugs')), ['a-bug.json'])
  assert.equal(json(k, 'parked', 'app', 'a-feature.json').parked.why, 'parked by you')
  assert.equal(json(k, 'parked', 'app', 'a-feature.json').kind, 'feature')
  assert.equal(k.read(k.tools, 'queue', 'items', 'a-feature.md'), 'Words.\n')
  assert.equal(last(k), 'parked: A bug.')
  assert.equal(k.run('queuedir', ['parkinbox', 'Nothing.', 'x']).status, 1)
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

test('replace on a pair rewrites its .md and fields from the new text', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  const fresh = k.write('new.item', '**One thing, new title.** *(M · behaviour)* New words.\nMore.\n')
  ok(k.run('queuedir', ['replace', 'tools', 'one', fresh, 'abc1234']))
  assert.equal(last(k), 'part: One thing. (abc1234)')
  const got = json(k, 'tools', 'one.json')
  assert.deepEqual([got.title, got.size, got.kind, got.content], ['One thing, new title.', 'M', 'behaviour', ['items/one.md']])
  assert.equal(k.read(k.tools, 'queue', 'items', 'one.md'), 'New words.\nMore.\n')
  const bad = k.write('bad.item', '**No end *(S · bug)* x\n')
  const ran = k.run('queuedir', ['replace', 'tools', 'one', bad])
  assert.equal(ran.status, 1)
  assert.equal(last(k), 'part: One thing. (abc1234)')
})

test('replace with words that have no bold title keeps the item\'s title, tag and Queued line and takes the new words', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  const before = json(k, 'tools', 'one.json')
  const fresh = k.write('new.item', 'Only the new words.\nMore.\n')
  ok(k.run('queuedir', ['replace', 'tools', 'one', fresh, 'abc1234']))
  const got = json(k, 'tools', 'one.json')
  assert.deepEqual([got.title, got.size, got.kind, got.queued], [before.title, before.size, before.kind, before.queued])
  assert.equal(k.read(k.tools, 'queue', 'items', 'one.md'), 'Only the new words.\nMore.\n')
})

test('replace on a pair keeps its group, steps and later .md', (t) => {
  const k = pairClone(t)
  const steps = [{ id: 's1', title: 'One', content: ['items/one-s1.md'], done: 'abc1234' }]
  pair(k, 'one', 'One thing.', { group: 'g', steps, content: ['items/one.md', 'items/one-s1.md'] })
  const fresh = k.write('new.item', '**One thing.** *(M · behaviour)* New words.\n')
  ok(k.run('queuedir', ['replace', 'tools', 'one', fresh]))
  const got = json(k, 'tools', 'one.json')
  assert.deepEqual([got.group, got.steps, got.content], ['g', steps, ['items/one.md', 'items/one-s1.md']])
})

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

test('sync commits an item of size XL', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  mkdirSync(join(k.tools, 'queue', 'tools'), { recursive: true })
  writeFileSync(join(k.tools, 'queue', 'tools', 'big.item'), item('Big.', 'XL'))
  ok(k.run('queuedir', ['sync']))
  assert.equal(JSON.parse(k.read(k.tools, 'queue', 'tools', 'big.json')).size, 'XL')
})

test('replace on a later or parked item keeps its head: Valuable, Queued, Parked, a need and Confirmed', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('good', item('Good idea.', 'S', 'bug', 'Valuable: worth a look\nConfirmed: "yes" (the maintainer)\n'))
  ok(k.run('queuedir', ['later', 'tools', 'Good idea.', 'worth a look']))
  const before = json(k, 'later', 'tools', 'good.json')
  const words = k.write('words.txt', 'New words, no title line.\n')      // no bold title: the item keeps its head
  ok(k.run('queuedir', ['replace', 'tools', 'Good idea.', words]))
  const after = json(k, 'later', 'tools', 'good.json')
  assert.deepEqual([after.title, after.valuable, after.queued, after.confirmed], [before.title, 'worth a look', before.queued, before.confirmed])
  assert.equal(k.read(k.tools, 'queue', 'items', 'good.md').trim(), 'New words, no title line.')
  const titled = k.write('titled.txt', '**Good idea.** *(S · bug)* Other words.\n')   // a bold title, no Valuable or Queued line
  ok(k.run('queuedir', ['replace', 'tools', 'Good idea.', titled]))
  const again = json(k, 'later', 'tools', 'good.json')
  assert.deepEqual([again.valuable, again.queued], ['worth a look', before.queued])
  k.add('held', item('Held thing.'))
  ok(k.run('queuedir', ['park', 'tools', 'Held thing.', 'waits for the mockup']))
  ok(k.run('queuedir', ['replace', 'tools', 'Held thing.', titled.replace('Good idea', 'Held thing')]))
  assert.equal(json(k, 'parked', 'tools', 'held.json').parked.why, 'waits for the mockup')
})

test('sync removes nothing while a queue folder is no lane, or when many files would go', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  const q = join(k.tools, 'queue')
  writeFileSync(join(q, 'items', 'stray.md'), 'No item names me.\n')
  mkdirSync(join(q, 'rust'))                          // a lane renamed in the code but not yet in the folders
  writeFileSync(join(q, 'rust', 'x.json'), '{}')
  git(q, 'add', '-A')
  git(q, 'commit', '-q', '-m', 'by hand')
  k.run('queuedir', ['sync'])
  assert.ok(existsSync(join(q, 'items', 'stray.md')))
  rmSync(join(q, 'rust'), { recursive: true })
  for (let i = 0; i < 6; i++) writeFileSync(join(q, 'items', `many-${i}.md`), 'No item names me.\n')
  git(q, 'add', '-A')
  git(q, 'commit', '-q', '-m', 'by hand')
  k.run('queuedir', ['sync'])
  assert.ok(existsSync(join(q, 'items', 'many-0.md')))
})
