// run-queue.sh queue-migrate tools (runner/ts/tools/queue-migrate.mjs): the tools' queue moves out of work.md and the
// tools' inbox into dev/queue/tools/, once: one file per item, its words unchanged but the number, its Pinned and Queued
// lines kept, a removal applied, an inbox item stamped when it has no Queued line; the counts said in queue.log; a count
// that differs removes what it wrote. Made-up clones with a bare origin (queuekit.mjs). Run:
//   node --test runner/ts/tests/queuemigrate.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { git, item, queueClone } from './queuekit.mjs'

const WORK_MD = `# Tools queue

Intro words.

## Queue (in order)

1. **First item.** *(S · bug)* First words.
   More of the first.
   Queued: 2026-10-20 09:30
2. **Pinned item.** *(M · feature)* Pinned words.
   Pinned: first
3. **Third item, to be removed.** *(S · polish)* Gone.
4. **Fourth item.** *(L · behaviour)* Fourth words.

## Waiting for the maintainer

- **Waiting.** Not in the queue.

## Done

- **Old.** *(S · bug)* abc1234: before.
`
const MIGRATE = new URL('../tools/queue-migrate.mjs', import.meta.url).href

// A clone whose work.md has <workMd>, and an inbox with one item and one removal
function migrating(t, workMd = WORK_MD) {
  const k = queueClone(t, workMd)
  const inbox = join(k.tools, 'inbox', 'tools')
  mkdirSync(inbox, { recursive: true })
  writeFileSync(join(inbox, '01-from-inbox.item'), item('From the inbox.', 'S', 'docs'))
  writeFileSync(join(inbox, 'remove-third.txt'), 'Third item, to be removed\n')
  return { ...k, inbox }
}
const said = (ran) => [ran.status, ran.stdout.trim()]

test('every item becomes a file with its words and pins, the removed one gone, the counts said', (t) => {
  const k = migrating(t)
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'moved 4'])
  assert.deepEqual(k.folder(), ['first-item.json', 'fourth-item.json', 'from-the-inbox.json', 'pinned-item.json'])
  const at = (id) => JSON.parse(k.read(k.tools, 'queue', 'tools', id + '.json'))
  assert.deepEqual([at('first-item').title, at('first-item').queued], ['First item.', '2026-10-20 09:30'])
  assert.equal(k.read(k.tools, 'queue', 'items', 'first-item.md'), 'First words.\n   More of the first.\n')
  assert.equal(at('pinned-item').pinned, true)
  assert.match(at('from-the-inbox').queued, /^\d{4}-\d\d-\d\d \d\d:\d\d$/)   // it had none
  assert.ok(k.log().includes("migration of the tools' queue: 4 planned, 4 written"))
  assert.deepEqual(k.onOrigin(), k.folder())        // pushed on `queue`
  assert.deepEqual(readdirSync(k.inbox).sort(), ['done'])   // the inbox files used
  assert.deepEqual(readdirSync(join(k.inbox, 'done')).sort(), ['01-from-inbox.item', 'remove-third.txt'])
})

test('run again it writes nothing twice, and says "already moved" once work.md has no Queue', (t) => {
  const k = migrating(t)
  k.run('queue-migrate', ['tools'])
  const before = k.onOrigin()
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'moved 0'])   // the Queue is still in work.md: to take out
  assert.deepEqual(k.onOrigin(), before)
  writeFileSync(join(k.tools, 'work.md'), WORK_MD.replace(/## Queue \(in order\)[\s\S]*?(?=## Waiting)/, ''))   // the Queue taken out
  git(k.clone, 'commit', '-qam', 'the Queue moved')
  git(k.clone, 'push', '-q', 'origin', 'main')
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'already moved'])
  assert.deepEqual(k.onOrigin(), before)
})

test('a file added before the move does not stop it: the others still move', (t) => {
  const k = migrating(t)
  k.run('queuedir', ['ensure'])
  k.add('early', item('Added early.'))
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'moved 4'])
  assert.equal(k.folder().length, 5)
})

test('a count that differs removes what was written and leaves work.md and the inbox alone', (t) => {
  const k = migrating(t)
  const lost = `import * as m from '${MIGRATE}'
import { unlinkSync } from 'node:fs'
q.ensure()
const lossy = (lane, name, text) => { const got = q.add(lane, name, text); unlinkSync(q.ROOT + '/' + lane + '/' + name + '.json'); return got }
console.log(JSON.stringify(m.migrate(${JSON.stringify(WORK_MD)}, lossy)))`
  assert.equal(k.node(lost), '[[],4]')              // one file lost on the way: the folder has 3 of 4
  assert.deepEqual(k.folder(), [])
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'items')), [])   // the .md files made are taken back too
  assert.ok(k.log().includes('the counts differ: nothing moved'))
  assert.equal(k.read(k.tools, 'work.md'), WORK_MD)
  assert.deepEqual(readdirSync(k.inbox).sort(), ['01-from-inbox.item', 'remove-third.txt'])
})

test('items written as bullets are moved too, the dash gone', (t) => {
  const k = queueClone(t, '## Queue (in order)\n\n- **First bullet.** *(S · bug)* x\n  more.\n- **Second bullet.** *(S · bug)* y\n\n## Done\n')
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'moved 2'])
  assert.deepEqual(k.folder(), ['first-bullet.json', 'second-bullet.json'])
  assert.equal(k.read(k.tools, 'queue', 'items', 'first-bullet.md'), 'x\n   more.\n')
})

test('app, bugs and tests lanes migrate from WORK.md, dev/tests-work.md and their inboxes into dev/queue/<lane>/', (t) => {
  const k = queueClone(t)
  writeFileSync(join(k.clone, 'WORK.md'),
    '## Bugs (in order)\n\n1. **Bug one.** *(S · bug)* b1\n\n## Queue (in order)\n\n1. **App one.** *(S · feature)* a1\n2. **Gone app.** *(S · polish)* g\n')
  writeFileSync(join(k.tools, 'tests-work.md'),
    '## Queue (in order)\n\n1. **test_x fails on v1.0.0.** *(S · bug)* t1\n')
  git(k.clone, 'add', '-A')
  git(k.clone, 'commit', '-qm', 'lists')
  git(k.clone, 'push', '-q', 'origin', 'main')
  mkdirSync(join(k.tools, 'inbox', 'bugs'), { recursive: true })
  writeFileSync(join(k.tools, 'inbox', 'remove-gone.txt'), 'Gone app\n')
  writeFileSync(join(k.tools, 'inbox', '01-app-two.item'), item('App two.', 'M', 'behaviour'))
  writeFileSync(join(k.tools, 'inbox', 'bugs', '01-bug-two.item'), item('Bug two.', 'S', 'bug'))
  assert.deepEqual(said(k.run('queue-migrate', ['app'])), [0, 'moved 2'])
  assert.deepEqual(said(k.run('queue-migrate', ['bugs'])), [0, 'moved 2'])
  assert.deepEqual(said(k.run('queue-migrate', ['tests'])), [0, 'moved 1'])
  assert.deepEqual(k.folder('app'), ['app-one.json', 'app-two.json'])
  assert.deepEqual(k.folder('bugs'), ['bug-one.json', 'bug-two.json'])
  assert.deepEqual(k.folder('tests'), ['test-x-fails-on-v1-0-0.json'])
  assert.deepEqual(k.onOrigin('app'), ['app-one.json', 'app-two.json'])
  assert.deepEqual(k.onOrigin('bugs'), ['bug-one.json', 'bug-two.json'])
  assert.deepEqual(k.onOrigin('tests'), ['test-x-fails-on-v1-0-0.json'])
})


test('a removal file also takes out the item already in the folder, parked as cut, and its file goes to done/', (t) => {
  const k = queueClone(t, '## Queue (in order)\n\n1. **Old one.** *(S · bug)* a\n2. **Keep one.** *(S · bug)* b\n')
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'moved 2'])
  const inbox = join(k.tools, 'inbox', 'tools')
  mkdirSync(inbox, { recursive: true })
  writeFileSync(join(inbox, 'remove-old.txt'), 'Old one\n')
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'moved 0'])
  assert.deepEqual(k.folder(), ['keep-one.json'])
  assert.deepEqual(k.onOrigin(), ['keep-one.json'])
  assert.deepEqual(readdirSync(join(inbox, 'done')), ['remove-old.txt'])
})

test('an item Placed last waits in later/ and does not stop the move', (t) => {
  const k = queueClone(t, '## Queue (in order)\n\n1. **First.** *(S · bug)* x\n2. **Last one.** *(S · bug)* y\n   Placed: last\n\n## Done\n')
  assert.deepEqual(said(k.run('queue-migrate', ['tools'])), [0, 'moved 2'])
  assert.deepEqual(k.folder(), ['first.json'])
  assert.deepEqual(k.folder('later/tools'), ['last-one.json'])
})
