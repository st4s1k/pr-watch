// The queue a build starts from (runner/ts/inbox.ts) on a made-up world: the inbox's items and the list's order in one
// commit, its message as the bash wrote it; a file not applied said, never silent; an apply that failed whole said; no
// queue folder or nothing new: the commit as it was; the first item of a list, a wrapped title read whole; the base
// pushed alone only when it is one WORK.md-only commit on main. The bash side: devboard/tests/test_buildloop.py. Run by
// node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyInbox, firstItem, saveQueue } from '../inbox.ts'

// A made-up queue folder: what inbox-apply.py and groom.py say, whether the folder and the commit go well
function inbox({ out = '', ok = true, moved = [], tree = true, committed = 'q1' } = {}) {
  const w = {
    said: [], commits: [],
    queueTree: () => tree,
    applyInbox: () => ({ ok, out }),
    sortList: () => moved,
    commitQueue: (message) => (w.commits.push(message), committed),
    say: (line) => w.said.push(line),
  }
  return w
}

test('new items and the moves the order made: one commit, its message the bash one', () => {
  const w = inbox({ out: 'A new bug.\nA polish.\n', moved: ['4 → 1 A small behaviour.'] })
  assert.equal(applyInbox(w, 'base'), 'q1')
  assert.deepEqual(w.commits, ['WORK.md: queued A new bug.; A polish.; groomed: 1 moved by the queue rule'])
  assert.deepEqual(w.said, ['  groomed: 4 → 1 A small behaviour.'])
})

test('a file not applied is said, and the rest goes on', () => {
  const w = inbox({ out: 'not queued: 18-new.item: its first line starts with a number\nKept.\n' })
  applyInbox(w, 'base')
  assert.deepEqual(w.said, ['  not queued: 18-new.item: its first line starts with a number'])
  assert.deepEqual(w.commits, ['WORK.md: queued Kept.'])
})

test('an apply that failed whole is said; nothing new: the commit as it was, none made', () => {
  const w = inbox({ ok: false })
  assert.equal(applyInbox(w, 'base'), 'base')
  assert.deepEqual(w.said, ['  inbox not applied: runner/inbox-apply.py failed (its error above in queue.log)'])
  assert.deepEqual(w.commits, [])
})

test('no queue folder, or a commit that failed: the commit as it was', () => {
  assert.equal(applyInbox(inbox({ out: 'New.', tree: false }), 'base'), 'base')
  assert.equal(applyInbox(inbox({ out: 'New.', committed: '' }), 'base'), 'base')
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
  assert.equal(firstItem('## Queue (in order)\n\n1. **No end\n\n2. **Next.** x\n', 'Queue'), '1. **No end')   // as it is
  assert.equal(firstItem(WORK, 'Bugs'), '')
  assert.equal(firstItem('# Work\n', 'Queue'), '')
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

test('any other base is not pushed: main moved, more files, no parent, or the push failed', () => {
  for (const r of [repo({ main: 'main1' }), repo({ changed: ['WORK.md', 'app.py'] }), repo({ parent: '', main: '' }),
    repo({ pushed: false })]) {
    assert.equal(saveQueue(r, 'base'), false)
    assert.deepEqual(r.said, [])
  }
})
