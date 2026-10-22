// The queue a build starts from (runner/ts/inbox.ts) on a made-up world: the inbox's items and the list's order in one
// commit, its message as the bash wrote it, and the inbox files in it; a file not applied said, never silent; an apply
// that failed whole said; no queue folder, nothing new or a commit that failed: the commit as it was and no file taken;
// an applied file found by the name it has now; the first item of a list, a wrapped title read whole; Stop's base
// pushed alone only when it is one WORK.md-only commit on main. The bash side: devboard/tests/test_buildloop.py. Run
// by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyInbox, firstItem, itemState, nowNamed, saveQueue } from '../inbox.ts'

// A made-up queue folder: what inbox-apply.py and groom.py say, whether the folder and the commit go well
function inbox({ out = '', ok = true, moved = [], tree = true, committed = 'q1', error = '' } = {}) {
  const w = {
    queueError: () => error,
    said: [], commits: [],
    queueTree: () => tree,
    applyInbox: () => ({ ok, out }),
    sortList: () => moved,
    commitQueue: (message) => (w.commits.push(message), committed),
    say: (line) => w.said.push(line),
  }
  return w
}

test('new items, a removal and the moves the order made: one commit, its message the bash one, the files it took', () => {
  const w = inbox({ out: 'A new bug.\t01-bug.item\ndropped Old\tremove-old.txt\n', moved: ['4 → 1 A small behaviour.'] })
  assert.deepEqual(applyInbox(w, 'base'), { commit: 'q1', files: ['01-bug.item', 'remove-old.txt'], added: ['A new bug.'] })
  assert.deepEqual(w.commits, ['WORK.md: queued A new bug.; dropped Old; groomed: 1 moved by the queue rule'])
  assert.deepEqual(w.said, ['  groomed: 4 → 1 A small behaviour.'])
})

test('an item written as a bullet and numbered: said, and counted apart from the moves', () => {
  const w = inbox({ out: '', moved: ['numbered (it was a bullet): A bullet.', '2 → 1 A bullet.'] })
  applyInbox(w, 'base')
  assert.deepEqual(w.commits, ['WORK.md: groomed: 1 moved by the queue rule; numbered: 1 written as a bullet'])
  assert.deepEqual(w.said, ['  groomed: numbered (it was a bullet): A bullet.', '  groomed: 2 → 1 A bullet.'])
})

test("groom's turn and 3-day lines are said, not counted as numbered", () => {
  const w = inbox({ moved: ['3 → 1 A.', 'turn M', 'waited 3 days: B. goes next'] })
  applyInbox(w, 'base')
  assert.deepEqual(w.said, ['  groomed: 3 → 1 A.', '  waited 3 days: B. goes next', '  groomed: turn M, 1 moved'])
  assert.deepEqual(w.commits, ['WORK.md: groomed: 1 moved by the queue rule'])
})

test('items stamped from git: said, one commit even with nothing else; a title with its own → is no move', () => {
  const w = inbox({ moved: ['stamped from git: A → B.', 'stamped from git: C.'] })
  assert.equal(applyInbox(w, 'base').commit, 'q1')
  assert.deepEqual(w.commits, ['WORK.md: Queued stamps from git: 2'])
  assert.deepEqual(w.said, ['  groomed: stamped from git: A → B.', '  groomed: stamped from git: C.'])
})

test('a file not applied is said, and the rest goes on', () => {
  const w = inbox({ out: 'not queued: 18-new.item: its first line starts with a number\nKept.\t02-kept.item\n' })
  assert.deepEqual(applyInbox(w, 'base').files, ['02-kept.item'])
  assert.deepEqual(w.said, ['  not queued: 18-new.item: its first line starts with a number'])
  assert.deepEqual(w.commits, ['WORK.md: queued Kept.'])
})

test('only the order moved: one commit, no file taken', () => {
  assert.deepEqual(applyInbox(inbox({ moved: ['2 → 1 X.'] }), 'base'), { commit: 'q1', files: [], added: [] })
})

test('the titles added: the queued ones, never a removal', () => {
  const w = inbox({ out: 'One.\t01-a.item\ndropped Old\tremove-old.txt\nTwo.\t02-b.item\n' })
  assert.deepEqual(applyInbox(w, 'base').added, ['One.', 'Two.'])
  assert.deepEqual(applyInbox(inbox({ out: 'dropped Old\tremove-old.txt\n' }), 'base').added, [])
})

test('an apply that failed whole is said; nothing new: the commit as it was, none made', () => {
  const w = inbox({ ok: false })
  assert.deepEqual(applyInbox(w, 'base'), { commit: 'base', files: [], added: [] })
  assert.deepEqual(w.said, ['  inbox not applied: runner/inbox-apply.py failed (its error above in queue.log)'])
  assert.deepEqual(w.commits, [])
})

test('no queue folder, or a commit that failed: the commit as it was, its files left in the inbox', () => {
  assert.deepEqual(applyInbox(inbox({ out: 'New.\t01-new.item', tree: false }), 'base'), { commit: 'base', files: [], added: [] })
  assert.deepEqual(applyInbox(inbox({ out: 'New.\t01-new.item', committed: '' }), 'base'), { commit: 'base', files: [], added: [] })
})

test('a queue folder that fails says why once, until a pass works', () => {
  const w = inbox({ out: 'New.\t01-new.item', tree: false, error: 'error: local changes would be overwritten' })
  applyInbox(w, 'base')
  applyInbox(w, 'base')
  assert.deepEqual(w.said, ['  inbox not applied: error: local changes would be overwritten'])
})

test('a refused queue commit says why once', () => {
  const w = inbox({ out: 'New.\t01-new.item', committed: '', error: 'queue change refused: WORK.md:3: a string' })
  applyInbox(w, 'base')
  applyInbox(w, 'base')
  assert.deepEqual(w.said, ['  queue change refused: WORK.md:3: a string'])
})

test('an applied file by the name it has now: its own, else moved down a place by queue-add.py; gone: none', () => {
  assert.equal(nowNamed('01-a.item', ['01-a.item', '02-b.item']), '01-a.item')
  assert.equal(nowNamed('01-a.item', ['01-b.item', '02-a.item', 'done']), '02-a.item')   // b queued at 1 meanwhile
  assert.equal(nowNamed('remove-x.txt', ['remove-x.txt']), 'remove-x.txt')
  assert.equal(nowNamed('01-a.item', ['done', '01-b.item']), '')
  assert.equal(nowNamed('remove-x.txt', ['done']), '')
})

const WORK = `# Work

## Queue (in order)

1. **A title that runs
   onto its next line.** *(S · bug)* Text.
2. **Second.** *(M · feature)* x

## Bugs (in order)

## Waiting for the maintainer

1. **Not a list item.** *(S · bug)* x
`

test("the first item of the runner's list, a wrapped title read whole; an empty list or none: ''", () => {
  assert.equal(firstItem(WORK, 'Queue'), 'A title that runs onto its next line.')
  assert.equal(firstItem('## Queue (in order)\n\n1. **Fix *x* now.** *(S · bug)* x\n', 'Queue'), 'Fix *x* now.')
  assert.equal(firstItem('## Queue (in order)\n\n1. **Begins "- **" here.** *(S · bug)* x\n', 'Queue'),
    'Begins "- **" here.')   // its closing ** follows no space
  assert.equal(firstItem('## Queue (in order)\n\n1. **No end\n\n2. **Next.** x\n', 'Queue'), '1. **No end')   // as it is
  assert.equal(firstItem(WORK, 'Bugs'), '')
  assert.equal(firstItem('# Work\n', 'Queue'), '')
})

test("what an item's builds are counted by: its whole text on one line, then its runner's own Next line", () => {
  assert.equal(itemState(WORK, 'Queue'), '1. **A title that runs onto its next line.** *(S · bug)* Text.\n')
  const work = (part, next, bug) => `## In progress\n\nNext: ${next}\nNext bug: ${bug}\n\n## Queue (in order)\n\n` +
    `1. **Parts.** *(S · bug)* Five parts.\n   Part ${part} built.\n2. **B.** x\n\n## Bugs (in order)\n\n1. **C.** y\n`
  assert.equal(itemState(work(1, 'Parts, 2.', 'C.'), 'Queue'), '1. **Parts.** *(S · bug)* Five parts. Part 1 built.\nNext: Parts, 2.')
  assert.equal(firstItem(work(1, 'x', 'C.'), 'Queue'), firstItem(work(2, 'x', 'C.'), 'Queue'))
  assert.notEqual(itemState(work(1, 'x', 'C.'), 'Queue'), itemState(work(2, 'x', 'C.'), 'Queue'))   // a part written
  assert.notEqual(itemState(work(1, 'x', 'C.'), 'Queue'), itemState(work(1, 'y', 'C.'), 'Queue'))   // the next part named
  assert.equal(itemState(work(1, 'x', 'C.'), 'Queue'), itemState(work(1, 'x', 'D.'), 'Queue'))      // the other runner's
  assert.equal(itemState(work(1, 'x', 'C.'), 'Bugs'), '1. **C.** y\nNext bug: C.')
  assert.equal(itemState(WORK, 'Bugs'), '')
  assert.equal(itemState('# Work\n', 'Queue'), '')
})

// A made-up ../pr-watch for the save: the base's parent, main, the files the base changed
function repo({ parent = 'main0', main = 'main0', changed = ['WORK.md'], pushed = true } = {}) {
  const w = {
    said: [], pushes: [],
    fetch: () => {},
    parentOf: () => parent,
    mainHead: () => main,
    changedIn: () => changed,
    pushMain: (sha) => (w.pushes.push(sha), pushed),
    say: (line) => w.said.push(line),
  }
  return w
}

test('a base that is one WORK.md-only commit on main is pushed, said', () => {
  const w = repo()
  assert.equal(saveQueue(w, 'base'), true)
  assert.deepEqual(w.pushes, ['base'])
  assert.deepEqual(w.said, ['  pushed the queue change (the build did not finish)'])
})

test("the tests runner's base, one dev/tests-work.md-only commit on main, is pushed too; the two files together are not", () => {
  const w = repo({ changed: ['dev/tests-work.md'] })
  assert.equal(saveQueue(w, 'base'), true)
  assert.deepEqual(w.pushes, ['base'])
  assert.equal(saveQueue(repo({ changed: ['WORK.md', 'dev/tests-work.md'] }), 'base'), false)
})

test('any other base is not pushed: main moved, more files, no parent, or the push failed', () => {
  for (const r of [repo({ main: 'main1' }), repo({ changed: ['WORK.md', 'app.py'] }), repo({ parent: '', main: '' }),
    repo({ pushed: false })]) {
    assert.equal(saveQueue(r, 'base'), false)
    assert.deepEqual(r.said, [])
  }
})
