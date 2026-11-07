// The queue as a folder of item files on a branch of its own (runner/ts/queuedir.mjs; dev/queue, branch `queue`): the
// branch is made empty and pushed, main never moves, two Macs adding at once both land, a finished item moves to
// done/<lane>/ with its line. Made-up clones with a bare origin (queuekit.mjs). Run:
//   node --test runner/ts/tests/queuedirgit.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { test } from 'node:test'
import { writePair } from '../item.mjs'
import { git, item, queueClone } from './queuekit.mjs'

const ok = (ran) => assert.equal(ran.status, 0, ran.stderr)
const last = (k) => git(k.origin, 'log', '-1', '--format=%s', 'queue')

test('ensure makes an empty branch, pushes it and leaves main where it was', (t) => {
  const k = queueClone(t)
  const before = git(k.clone, 'rev-parse', 'main')
  ok(k.run('queuedir', ['ensure']))
  assert.equal(git(join(k.tools, 'queue'), 'rev-parse', '--abbrev-ref', 'HEAD'), 'queue')   // the worktree of branch queue
  assert.equal(git(k.origin, 'rev-parse', '--verify', 'queue'), git(k.clone, 'rev-parse', 'queue'))
  assert.equal(git(k.origin, 'ls-tree', '-r', '--name-only', 'queue'), '')   // nothing in it yet
  assert.equal(git(k.clone, 'rev-parse', 'main'), before)
  assert.equal(git(k.origin, 'rev-parse', 'main'), before)
  assert.ok(!git(k.clone, 'status', '--porcelain', 'dev').includes('queue'))   // main ignores dev/queue
  ok(k.run('queuedir', ['ensure']))                 // again: nothing to do
})

test("ensure takes origin's branch when it has one", (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('first', item('First one.'))
  const other = k.secondClone()
  ok(k.run('queuedir', ['ensure'], other))
  assert.deepEqual(k.folder('tools', other), ['first.json'])
})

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

test('a finished item moves to done with its sha, in one commit', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('one', item('One thing.'))
  ok(k.run('queuedir', ['done', 'tools', 'One thing.', 'abc1234']))
  assert.deepEqual(k.folder(), [])
  assert.deepEqual(json(k, 'done', 'tools', 'one.json').done, { sha: 'abc1234' })
  assert.equal(last(k), 'done: One thing. (abc1234)')
  assert.equal(git(k.origin, 'ls-tree', '-r', '--name-only', 'queue'), 'done/tools/one.json\nitems/one.md')
})

test('remove and replace commit on the branch with the words given', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('one', item('One thing.'))
  k.add('two', item('Two things.'))
  ok(k.run('queuedir', ['remove', 'tools', 'Two', 'parked']))
  assert.equal(last(k), 'parked: Two things.')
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

test('park moves a tools item to parked/tools with parked {at, why}; unpark puts it back without it', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('one', item('One thing.'))
  ok(k.run('queuedir', ['park', 'tools', 'One thing.', 'parked by you']))
  assert.deepEqual(k.folder(), [])
  assert.deepEqual(k.folder('parked/tools'), ['one.json'])
  assert.match(json(k, 'parked', 'tools', 'one.json').parked.at, /^\d{4}-\d\d-\d\d \d\d:\d\d$/)
  assert.equal(json(k, 'parked', 'tools', 'one.json').parked.why, 'parked by you')
  assert.equal(last(k), 'parked: One thing.')
  ok(k.run('queuedir', ['unpark', 'tools', 'One thing.']))
  assert.deepEqual(k.folder('parked/tools'), [])
  assert.equal(json(k, 'tools', 'one.json').parked, undefined)
  assert.equal(json(k, 'tools', 'one.json').title, 'One thing.')
  assert.equal(last(k), 'unparked: One thing.')
  const gone = k.run('queuedir', ['unpark', 'tools', 'Not there'])
  assert.notEqual(gone.status, 0)
})

test('retry pins the item and marks it Retry alone, it stays queued; unpark drops the mark', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('one', item('One thing.'))
  ok(k.run('queuedir', ['retry', 'tools', 'One thing.', 'no commit']))
  assert.deepEqual(k.folder(), ['one.json'])
  assert.equal(json(k, 'tools', 'one.json').pinned, true)
  assert.equal(json(k, 'tools', 'one.json').retry, 'no commit')
  assert.equal(last(k), 'retry alone: One thing.')
  ok(k.run('queuedir', ['park', 'tools', 'One thing.', 'again']))
  ok(k.run('queuedir', ['unpark', 'tools', 'One thing.']))
  assert.equal(json(k, 'tools', 'one.json').retry, undefined)
})

test('a dropped item is deleted (git keeps it), or goes to later/ with a Valuable line; a merged one leaves with one queue.log line', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('one', item('One thing.'))
  ok(k.run('queuedir', ['drop', 'tools', 'One thing.', 'board polish']))
  assert.deepEqual(k.folder(), [])
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked')))
  assert.ok(!existsSync(join(k.tools, 'queue', 'items', 'one.md')))
  assert.equal(last(k), 'cut: One thing.')
  const line = k.log().split('\n').find((l) => l.includes('One thing.: queued → gone'))
  assert.match(line, /tools: One thing\.: queued → gone \(board polish; restore from [0-9a-f]+\) by hand$/)
  const sha = /restore from ([0-9a-f]+)/.exec(line)[1]
  assert.equal(git(join(k.tools, 'queue'), 'show', `${sha}:tools/one.json`).includes('"title": "One thing."'), true)
  assert.equal(git(join(k.tools, 'queue'), 'show', `${sha}:items/one.md`), 'Words of One thing..')
  k.add('good', item('Good idea.', 'S', 'bug', 'Valuable: worth a look\n'))
  ok(k.run('queuedir', ['drop', 'tools', 'Good idea.', 'not now']))
  assert.deepEqual(k.folder('later/tools'), ['good.json'])
  assert.equal(json(k, 'later', 'tools', 'good.json').cut, undefined)
  assert.equal(json(k, 'later', 'tools', 'good.json').valuable, 'worth a look')
  assert.match(k.log(), /tools: Good idea\.: queued → later \(not now\) by hand/)
  k.add('two', item('Two things.'))
  ok(k.run('queuedir', ['drop', 'tools', 'Two things.', 'folded into "X"']))   // a fold leaves outright
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked')))
  assert.match(k.log(), /tools: Two things\.: queued → gone \(folded into "X"\) by hand/)
  k.add('shipped', item('Shipped thing.'))
  ok(k.run('queuedir', ['drop', 'tools', 'Shipped thing.', 'shipped in abc1234']))   // a shipped item leaves outright
  assert.match(k.log(), /tools: Shipped thing\.: queued → gone \(shipped in abc1234\) by hand/)
  k.add('three', item('Three things.'))
  ok(k.run('queuedir', ['remove', 'tools', 'Three things.', 'parked']))
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked')))
  assert.ok(!existsSync(join(k.tools, 'queue', 'archive')))
})

test('the same title and text are parked once; another text of the same name gets a number', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  assert.equal(k.node("console.log([q.keepParked('app', 'x', '**X.** a\\n', 'cut: one'), q.keepParked('app', 'x', '**X.** a', 'cut: two'), " +
    "q.keepParked('app', 'x', '**X.** b', 'cut: three')].join(' '))"), 'x x x-2')
  assert.equal(json(k, 'parked', 'app', 'x.json').cut.why, 'one')
  assert.equal(json(k, 'parked', 'app', 'x-2.json').cut.why, 'three')
  assert.equal(k.node(`console.log(q.cutListed('3. **A bug.** *(S · bug)* Text.\\n    Its next line.\\n      Nested.', 'dropped'))`), 'a-bug')
  assert.equal(json(k, 'parked', 'bugs', 'a-bug.json').cut.why, 'dropped')
  assert.equal(k.read(k.tools, 'queue', 'items', 'a-bug.md'), 'Text.\nIts next line.\n  Nested.\n')   // the list's indent out, any width
  assert.equal(k.node(`console.log(q.cutListed('- **Old.** *(S · bug)* Text.', 'merged into "New"'))`), 'null')   // leaves outright
  assert.equal(k.node(`console.log(q.cutListed('1. **Fixed.** *(S · bug)* Text.', 'fixed'))`), 'null')
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked', 'bugs', 'old.json')))
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked', 'bugs', 'fixed.json')))
  // a park is never swallowed by an older cut copy: the copy took the id y-2
  k.node("q.add('app', 'y', '**Y.** a'); q.keepParked('app', 'y', '**Y.** a', 'cut: old'); q.park('app', 'y', 'build failed')")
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

test('a name taken gets a number; an unknown item is said, and the lock is let go', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.add('same', item('Same.'))
  k.add('same', item('Same, but another.'))
  assert.deepEqual(k.folder(), ['same-2.json', 'same.json'])
  const ran = k.run('queuedir', ['done', 'tools', 'Not there', 'abc1234'])
  assert.notEqual(ran.status, 0)
  assert.ok(ran.stderr.includes("no tools item 'Not there'"), ran.stderr)
  assert.ok(!readdirSync(join(k.tools, 'state')).some((n) => n.startsWith('queue-folder.lock')))   // never held 2 min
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

test('a finished item never writes over an earlier record of the same name', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  for (const sha of ['aaa1111', 'bbb2222']) {
    k.add('docs-sweep', item('Docs sweep.'))
    ok(k.run('queuedir', ['done', 'tools', sha === 'aaa1111' ? 'docs-sweep' : 'docs-sweep-2', sha]))
  }
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'done', 'tools')).sort(), ['docs-sweep-2.json', 'docs-sweep.json'])
  assert.equal(json(k, 'done', 'tools', 'docs-sweep.json').done.sha, 'aaa1111')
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

test('a pair done goes to done/tools/<id>.json with done.sha, the .md untouched', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  ok(k.run('queuedir', ['done', 'tools', 'One thing.', 'abc1234']))
  assert.deepEqual(k.folder(), [])
  assert.deepEqual(json(k, 'done', 'tools', 'one.json').done, { sha: 'abc1234' })
  assert.equal(k.read(k.tools, 'queue', 'items', 'one.md'), 'Words of One thing.\n')
  assert.equal(last(k), 'done: One thing. (abc1234)')
  assert.deepEqual(onBranch(k), ['done/tools/one.json', 'items/one.md'])
  pair(k, 'two', 'Two things.')
  ok(k.run('queuedir', ['done', 'tools', 'Two things.', 'v1.2.3']))      // a release: its version
  assert.deepEqual(json(k, 'done', 'tools', 'two.json').done, { version: 'v1.2.3' })
})

test('a done with no sha is refused with one line, nothing moved', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  const before = git(k.origin, 'rev-parse', 'queue')
  const ran = k.run('queuedir', ['done', 'tools', 'One thing.', 'none'])
  assert.equal(ran.status, 1)
  assert.equal(ran.stderr.trim().split('\n').length, 1, ran.stderr)
  assert.ok(ran.stderr.includes('"none"'), ran.stderr)
  assert.deepEqual(k.folder(), ['one.json'])
  assert.ok(!existsSync(join(k.tools, 'queue', 'done')))
  assert.equal(git(k.origin, 'rev-parse', 'queue'), before)
})

test('a pair parked has parked {at, why}; unpark puts it back without it and with a new queued time', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.', { queued: '2026-10-23 08:00' })
  ok(k.run('queuedir', ['park', 'tools', 'One thing.', 'a question']))
  assert.deepEqual(k.folder(), [])
  const parked = json(k, 'parked', 'tools', 'one.json')
  assert.match(parked.parked.at, /^\d{4}-\d\d-\d\d \d\d:\d\d$/)
  assert.equal(parked.parked.why, 'a question')
  assert.equal(last(k), 'parked: One thing.')
  ok(k.run('queuedir', ['unpark', 'tools', 'One thing.']))
  assert.equal(json(k, 'tools', 'one.json').parked, undefined)
  assert.equal(json(k, 'tools', 'one.json').title, 'One thing.')
  assert.ok(json(k, 'tools', 'one.json').queued > '2026-10-23 08:00', 'the age starts again')
  assert.match(k.log(), /tools: One thing\.: parked → queued \(.+\) by hand/)
  assert.deepEqual(onBranch(k), ['items/one.md', 'tools/one.json'])
  assert.equal(last(k), 'unparked: One thing.')
})

test('a pair dropped is deleted with its .md and one restore line; with valuable it goes to later/ without cut', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  ok(k.run('queuedir', ['drop', 'tools', 'One thing.', 'board polish']))
  assert.deepEqual(onBranch(k), [''])
  const sha = /restore from ([0-9a-f]+)/.exec(k.log())[1]
  assert.equal(git(join(k.tools, 'queue'), 'show', `${sha}:tools/one.json`).includes('"id": "one"'), true)
  assert.equal(last(k), 'cut: One thing.')
  pair(k, 'good', 'Good idea.', { valuable: 'worth a look' })
  ok(k.run('queuedir', ['drop', 'tools', 'Good idea.', 'not now']))
  assert.deepEqual(onBranch(k), ['items/good.md', 'later/tools/good.json'])
  assert.equal(json(k, 'later', 'tools', 'good.json').cut, undefined)
  pair(k, 'two', 'Two things.')
  ok(k.run('queuedir', ['drop', 'tools', 'Two things.', 'folded into "X"']))
  assert.deepEqual(onBranch(k), ['items/good.md', 'later/tools/good.json'])
  const said = k.log().split('\n').filter((l) => l.includes('Two things.'))
  assert.equal(said.length, 1)
  assert.ok(said[0].endsWith('queue folder: tools: Two things.: queued → gone (folded into "X") by hand'), said[0])
})

test('a drop of an item not in git yet is refused and kept', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.', {}, false)           // written, not committed
  const ran = k.run('queuedir', ['drop', 'tools', 'One thing.', 'board polish'])
  assert.equal(ran.status, 1)
  assert.match(ran.stderr, /tools\/one\.json: not in git yet, kept/)
  assert.deepEqual(k.folder(), ['one.json'])
  assert.ok(existsSync(join(k.tools, 'queue', 'items', 'one.md')))
  assert.match(k.log(), / {3}not queued: queue move: tools\/one\.json: not in git yet, kept/)
})

test('later and queue-it move an item, each with one queue.log line naming from, to, why and who', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.', { queued: '2026-10-23 08:00' })
  pair(k, 'two', 'Two things.')
  ok(k.run('queuedir', ['later', 'tools', 'One thing.', 'a good idea'], undefined, { QUEUE_BY: 'the test' }))
  assert.deepEqual(k.folder(), ['two.json'])
  assert.equal(json(k, 'later', 'tools', 'one.json').valuable, 'a good idea')
  assert.equal(last(k), 'later: One thing.')
  assert.match(k.log(), /tools: One thing\.: queued → later \(a good idea\) by the test/)
  ok(k.run('queuedir', ['park', 'tools', 'Two things.', 'a question']))
  ok(k.run('queuedir', ['later', 'tools', 'Two things.', 'a thought']))
  assert.deepEqual(k.folder('parked/tools'), [])
  assert.equal(json(k, 'later', 'tools', 'two.json').parked, undefined)
  assert.match(k.log(), /tools: Two things\.: parked → later \(a thought\) by hand/)
  ok(k.run('queuedir', ['queue-it', 'tools', 'One thing.']))
  assert.deepEqual(k.folder('later/tools'), ['two.json'])
  const back = json(k, 'tools', 'one.json')
  assert.ok(back.queued > '2026-10-23 08:00', 'a new queued time')
  assert.equal(back.valuable, 'a good idea')
  assert.equal(last(k), 'queued again: One thing.')
  assert.match(k.log(), /tools: One thing\.: later → queued \(.+\) by hand/)
  const gone = k.run('queuedir', ['later', 'tools', 'Not there', 'x'])
  assert.equal(gone.status, 1)
  assert.equal(k.run('queuedir', ['queue-it', 'tools', 'Not there']).status, 1)
})

test('remove finds a queued, a later and a parked item', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  pair(k, 'two', 'Two things.')
  pair(k, 'three', 'Three things.')
  ok(k.run('queuedir', ['later', 'tools', 'Two things.', 'idea']))
  ok(k.run('queuedir', ['park', 'tools', 'Three things.', 'a question']))
  for (const title of ['One thing.', 'Two things.', 'Three things.']) ok(k.run('queuedir', ['remove', 'tools', title, 'parked']))
  assert.deepEqual(onBranch(k), [''])
  assert.equal(k.log().split('\n').filter((l) => l.includes('→ gone')).length, 3, k.log())
})

test('a failed move rolls back: nothing half-moved, one Errors row', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  ok(k.run('queuedir', ['park', 'tools', 'One thing.', 'a question']))
  const parked = join(k.tools, 'queue', 'parked', 'tools')
  chmodSync(parked, 0o555)                          // the old file cannot be removed
  try {
    const ran = k.run('queuedir', ['later', 'tools', 'One thing.', 'idea'])
    assert.equal(ran.status, 1)
    assert.ok(existsSync(join(parked, 'one.json')))
    assert.ok(!existsSync(join(k.tools, 'queue', 'later', 'tools', 'one.json')))
    assert.equal(k.log().split('\n').filter((l) => l.includes('not queued: queue move:')).length, 1, k.log())
  } finally {
    chmodSync(parked, 0o755)
  }
})

test('remove deletes a pair\'s JSON and .md', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.')
  pair(k, 'two', 'Two things.')
  ok(k.run('queuedir', ['remove', 'tools', 'Two things.', 'parked']))
  assert.equal(last(k), 'parked: Two things.')
  assert.deepEqual(onBranch(k), ['items/one.md', 'tools/one.json'])
  ok(k.run('queuedir', ['park', 'tools', 'One thing.', 'why']))
  const gone = k.node("q.forget('tools', 'one'); console.log(q.save('forgot'))")
  assert.equal(gone, 'true')
  assert.deepEqual(onBranch(k), [''])
})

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

test('replace on a pair keeps its group, steps and later .md; a move onto a record there is refused; a park with a broken why too', (t) => {
  const k = pairClone(t)
  const steps = [{ id: 's1', title: 'One', content: ['items/one-s1.md'], done: 'abc1234' }]
  pair(k, 'one', 'One thing.', { group: 'g', steps, content: ['items/one.md', 'items/one-s1.md'] })
  const fresh = k.write('new.item', '**One thing.** *(M · behaviour)* New words.\n')
  ok(k.run('queuedir', ['replace', 'tools', 'one', fresh]))
  const got = json(k, 'tools', 'one.json')
  assert.deepEqual([got.group, got.steps, got.content], ['g', steps, ['items/one.md', 'items/one-s1.md']])
  const before = git(k.origin, 'rev-parse', 'queue')
  const line = k.run('queuedir', ['park', 'tools', 'One thing.', 'two\nlines'])
  assert.equal(line.status, 1)
  assert.deepEqual(k.folder(), ['one.json'])
  ok(k.run('queuedir', ['done', 'tools', 'One thing.', 'abc1234']))
  pair(k, 'one', 'One again.', {}, false)            // the same id queued again while its record is in done/
  const again = k.run('queuedir', ['done', 'tools', 'One again.', 'def5678'])
  assert.equal(again.status, 1)
  assert.ok(again.stderr.includes('already there'), again.stderr)
  assert.equal(json(k, 'done', 'tools', 'one.json').done.sha, 'abc1234')
  assert.notEqual(git(k.origin, 'rev-parse', 'queue'), before)
})

test('add writes a pair; an id taken in any lane or state gets -2', (t) => {
  const k = pairClone(t)
  assert.equal(k.node("console.log(q.add('app', 'x', '**X.** *(M · feature)* Words.\\nQueued: 2026-10-27 12:00'))"), 'x')
  const got = json(k, 'app', 'x.json')
  assert.deepEqual([got.title, got.size, got.kind, got.queued, got.content], ['X.', 'M', 'feature', '2026-10-27 12:00', ['items/x.md']])
  assert.equal(k.read(k.tools, 'queue', 'items', 'x.md'), 'Words.\n')
  assert.equal(k.node("console.log(q.add('bugs', 'x', '**X again.** *(S · bug)* More.'))"), 'x-2')   // taken in another lane
  k.node("q.park('app', 'x', 'why')")
  assert.equal(k.node("console.log(q.add('app', 'x', '**X third.** *(S · bug)* More.'))"), 'x-3')   // taken by a parked one
  assert.equal(k.node("console.log(q.add('tools', 'z', '**Z.** *(S · bug)* Words.\\nPlaced: last'))"), 'z')
  assert.deepEqual(k.folder('later/tools'), ['z.json'])                                              // Placed last waits in later/
  assert.equal(k.node("console.log(q.add('tools', 'w', '**W.** *(S · weird)* Words.'))"), 'w')       // any one-word kind is written
  assert.equal(json(k, 'tools', 'w.json').kind, 'weird')
  assert.ok(JSON.parse(k.node("console.log(JSON.stringify(q.add('tools', 'v', 'words, no bold title')))")).refused.includes('no bold title'))
  assert.ok(!existsSync(join(k.tools, 'queue', 'items', 'v.md')))                                   // refused: nothing written
})

test('a move of an old .item is refused with one line, nothing moved', (t) => {
  const k = pairClone(t)
  mkdirSync(join(k.tools, 'queue', 'tools'), { recursive: true })
  writeFileSync(join(k.tools, 'queue', 'tools', 'old.item'), item('Old one.'))
  for (const how of [['done', 'tools', 'Old one.', 'abc1234'], ['park', 'tools', 'Old one.', 'why'], ['drop', 'tools', 'Old one.', 'why']]) {
    const ran = k.run('queuedir', how)
    assert.equal(ran.status, 1, how[0])
    assert.equal(ran.stderr.trim(), 'tools/old: not a pair yet (waits for the conversion)')
  }
  assert.deepEqual(k.folder(), ['old.item'])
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

test('a whole name beats a start of a title in another folder; remove with any word deletes a later or parked item', (t) => {
  const k = pairClone(t)
  pair(k, 'long', 'Board polish two.')
  pair(k, 'short', 'Board polish.')
  ok(k.run('queuedir', ['park', 'tools', 'Board polish.', 'a question']))
  ok(k.run('queuedir', ['later', 'tools', 'Board polish.', 'idea']))   // the parked one, not the queued "Board polish two."
  assert.deepEqual(k.folder(), ['long.json'])
  assert.deepEqual(k.folder('later/tools'), ['short.json'])
  ok(k.run('queuedir', ['remove', 'tools', 'Board polish.', 'shipped in abc1234']))   // another word, a later item: deleted
  assert.deepEqual(k.folder('later/tools'), [])
  assert.deepEqual(k.folder(), ['long.json'])
})

test('a delete of an item changed since its commit is refused and kept; a queue-it one with valuable goes back to later on a cut', (t) => {
  const k = pairClone(t)
  pair(k, 'one', 'One thing.', { valuable: 'worth a look' })
  writeFileSync(join(k.tools, 'queue', 'items', 'one.md'), 'Edited by hand.\n')
  const ran = k.run('queuedir', ['remove', 'tools', 'One thing.', 'parked'])
  assert.equal(ran.status, 1)
  assert.match(ran.stderr, /tools\/one\.json: changed since the last commit, kept/)
  assert.deepEqual(k.folder(), ['one.json'])
  ok(k.run('queuedir', ['sync']))                   // the edit is committed
  ok(k.run('queuedir', ['later', 'tools', 'One thing.', 'idea']))
  ok(k.run('queuedir', ['queue-it', 'tools', 'One thing.']))
  ok(k.run('queuedir', ['drop', 'tools', 'One thing.', 'not now']))
  assert.deepEqual(k.folder('later/tools'), ['one.json'])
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

// A pair written straight into parked/<lane>/ (committed by a sync), with its Waits
function parkedPair(k, lane, id, waits) {
  const root = join(k.tools, 'queue')
  writePair(root, 'parked', { id, title: `Title of ${id}.`, size: 'S', kind: 'bug', lane, content: [`items/${id}.md`],
    confirmed: [], waits, needs: [], steps: [], parked: { at: '2026-10-23 08:00', why: 'a wait' } }, `Words of ${id}\n`)
  ok(k.run('queuedir', ['sync']))
}

test('unparkAll moves parked pairs back, one queue.log line each, one commit; a failed one stays with one Errors row', (t) => {
  const k = pairClone(t)
  parkedPair(k, 'tools', 'one', ['maintenance mode'])
  parkedPair(k, 'app', 'two', ['maintenance mode'])
  const lockedDir = join(k.tools, 'queue', 'parked', 'app')
  chmodSync(lockedDir, 0o555)                       // the app one cannot leave parked/app
  try {
    const went = JSON.parse(k.node(`process.env.QUEUE_BY = 'the watchdog'
      console.log(JSON.stringify(q.unparkAll([{ lane: 'tools', id: 'one', why: 'maintenance mode' },
        { lane: 'app', id: 'two', why: 'maintenance mode' }])))`))
    assert.deepEqual(went.map((b) => b.id), ['one'])
  } finally {
    chmodSync(lockedDir, 0o755)
  }
  assert.deepEqual(k.folder('tools'), ['one.json'])
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked', 'tools', 'one.json')))
  assert.equal(json(k, 'tools', 'one.json').parked, undefined)
  assert.deepEqual(json(k, 'tools', 'one.json').waits ?? [], [])   // met: a later park is not undone
  assert.ok(existsSync(join(k.tools, 'queue', 'parked', 'app', 'two.json')))
  assert.deepEqual(k.folder('app'), [])
  assert.match(k.log(), /tools: Title of one\.: parked → queued \(maintenance mode\) by the watchdog/)
  assert.equal(k.log().split('\n').filter((l) => l.includes('not queued: queue move:')).length, 1, k.log())
  assert.equal(last(k), 'unparked: 1 item (maintenance mode)')
})

test('parkFacts lists parked items with their waits, done and open ids, and maintenance from state/MAINTENANCE', (t) => {
  const k = pairClone(t)
  parkedPair(k, 'tools', 'one', ['state machine step 6', 'maintenance mode'])
  pair(k, 'sm-step6-2', 'Queued step.')
  pair(k, 'sm-step6-1', 'Done step.')
  ok(k.run('queuedir', ['done', 'tools', 'Done step.', 'abc1234']))
  const read = () => JSON.parse(k.node('console.log(JSON.stringify(q.parkFacts()))'))
  const got = read()
  assert.deepEqual(got.parked, [{ lane: 'tools', id: 'one', title: 'Title of one.', waits: ['state machine step 6', 'maintenance mode'] }])
  assert.deepEqual(got.facts, { maintenance: false, done: ['sm-step6-1'], open: ['sm-step6-2', 'one'] })
  writeFileSync(join(k.tools, 'state', 'MAINTENANCE'), '')
  assert.equal(read().facts.maintenance, true)
})

const SORT_STEPS = `[{ lane: 'tools', id: 'w', do: 'waits', why: "the maintainer's word" },
  { lane: 'tools', id: 'l', do: 'later', why: 'worth it' },
  { lane: 'tools', id: 'r', do: 'remove', why: 'cut for a reason' },
  { lane: 'tools', id: 'u', do: 'unpark', why: 'back with its needs' },
  { lane: 'tools', id: 'absent', do: 'remove', why: 'not parked' }]`

test('sortParked moves each step once, one log line each, one commit, then the marker', (t) => {
  const k = pairClone(t)
  for (const id of ['w', 'l', 'r', 'u']) parkedPair(k, 'tools', id, [])
  const sort = () => k.node(`process.env.QUEUE_BY = 'the watchdog'
    console.log(JSON.stringify(q.sortParked(${SORT_STEPS.replace(/\n\s*/g, ' ')})))`)
  assert.equal(JSON.parse(sort()), 'Parked items sorted once: 1 got a Waits line, 1 to later, 1 deleted, 1 back in its queue')
  assert.deepEqual(json(k, 'parked', 'tools', 'w.json').waits, ["the maintainer's word"])
  assert.equal(json(k, 'later', 'tools', 'l.json').valuable, 'worth it')
  assert.ok(!existsSync(join(k.tools, 'queue', 'parked', 'tools', 'r.json')))
  assert.deepEqual(k.folder('tools'), ['u.json'])
  assert.equal(json(k, 'tools', 'u.json').parked, undefined)
  assert.match(k.log(), /Title of l\.: parked → later \(worth it\) by the watchdog/)
  assert.match(k.log(), /Title of r\.: parked → gone \(cut for a reason; restore from [0-9a-f]+\)/)
  assert.match(k.log(), /Title of u\.: parked → queued \(back with its needs\) by the watchdog/)
  assert.match(k.log(), /Title of w\.: parked → parked \(waits: the maintainer's word\)/)
  assert.equal(last(k), 'queue: parked items sorted once (4)')
  assert.ok(existsSync(join(k.tools, 'state', '.parked-sorted')))
  assert.equal(JSON.parse(sort()), null)            // the marker: never again
  assert.equal(last(k), 'queue: parked items sorted once (4)')
})

test('a refused sort step is one Errors row, no marker, tried at the next call', (t) => {
  const k = pairClone(t)
  parkedPair(k, 'app', 'two', [])
  parkedPair(k, 'tools', 'one', [])
  const lockedDir = join(k.tools, 'queue', 'parked', 'app')
  chmodSync(lockedDir, 0o555)
  const steps = `[{ lane: 'app', id: 'two', do: 'later', why: 'worth it' }, { lane: 'tools', id: 'one', do: 'waits', why: 'maintenance mode' }]`
  try {
    const line = JSON.parse(k.node(`console.log(JSON.stringify(q.sortParked(${steps})))`))
    assert.equal(line, 'Parked items sorted once: 1 got a Waits line')
  } finally {
    chmodSync(lockedDir, 0o755)
  }
  assert.deepEqual(json(k, 'parked', 'tools', 'one.json').waits, ['maintenance mode'])
  assert.ok(existsSync(join(k.tools, 'queue', 'parked', 'app', 'two.json')))
  assert.equal(k.log().split('\n').filter((l) => l.includes('not queued: queue move:')).length, 1, k.log())
  assert.ok(!existsSync(join(k.tools, 'state', '.parked-sorted')))
  assert.equal(JSON.parse(k.node(`console.log(JSON.stringify(q.sortParked(${steps})))`)), 'Parked items sorted once: 1 to later')   // the one that is left
  assert.ok(existsSync(join(k.tools, 'state', '.parked-sorted')))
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
