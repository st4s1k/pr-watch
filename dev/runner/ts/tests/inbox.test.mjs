// The queue a build starts from (runner/ts/inbox.ts) on a made-up world: the inbox applied into the queue folder, the
// titles of the items it added (never a removal); a file not applied said, never silent; an apply that failed whole
// said; the first item of a list, a wrapped title read whole; what its builds are counted by: its text; Stop's base
// pushed alone only when it is one old WORK.md-only commit on main. The bash side: buildreal.test.mjs. Run
// by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyInbox, firstItem, itemState, saveQueue } from '../inbox.ts'

// A made-up queue folder: what the inbox's apply says, and whether it went well
function inbox({ out = '', ok = true } = {}) {
  const w = {
    said: [],
    applyInbox: () => ({ ok, out }),
    say: (line) => w.said.push(line),
  }
  return w
}

test('the titles added: the queued ones, never a removal', () => {
  const w = inbox({ out: 'One.\t01-a.item\ndropped Old\tremove-old.txt\nTwo.\t02-b.item\n' })
  assert.deepEqual(applyInbox(w), ['One.', 'Two.'])
  assert.deepEqual(w.said, [])
  assert.deepEqual(applyInbox(inbox({ out: 'dropped Old\tremove-old.txt\n' })), [])
})

test('a file not applied is said, and the rest goes on', () => {
  const w = inbox({ out: 'not queued: 18-new.item: its first line starts with a number\nKept.\t02-kept.item\n' })
  assert.deepEqual(applyInbox(w), ['Kept.'])
  assert.deepEqual(w.said, ['  not queued: 18-new.item: its first line starts with a number'])
})

test('an apply that failed whole is said; nothing new: no titles', () => {
  const w = inbox({ ok: false })
  assert.deepEqual(applyInbox(w), [])
  assert.deepEqual(w.said, ['  inbox not applied: inbox-apply failed (its error above in queue.log)'])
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

test("what an item's builds are counted by: its whole text on one line; a part built changes it", () => {
  assert.equal(itemState(WORK, 'Queue'), '1. **A title that runs onto its next line.** *(S · bug)* Text.')
  const work = (part) => `## Queue (in order)\n\n1. **Parts.** *(S · bug)* Five parts.\n   Part ${part} built.\n2. **B.** x\n\n` +
    '## Bugs (in order)\n\n1. **C.** y\n'
  assert.equal(itemState(work(1), 'Queue'), '1. **Parts.** *(S · bug)* Five parts. Part 1 built.')
  assert.equal(firstItem(work(1), 'Queue'), firstItem(work(2), 'Queue'))
  assert.notEqual(itemState(work(1), 'Queue'), itemState(work(2), 'Queue'))   // a part written
  assert.equal(itemState(work(1), 'Bugs'), '1. **C.** y')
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
