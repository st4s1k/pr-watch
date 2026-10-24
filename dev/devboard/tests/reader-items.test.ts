// The board reads a list's items as the runner does (runner/ts/queuefile.ts): an item whose title runs onto its next line
// is listed with its whole title on one line, its size and kind, in the tools' queue, the Queue and the Bugs alike
// (2026-10-13: three tools items wrapped at 116 columns were missing from the board, while the runner built them).
// The runner's own count of the same text: test_items.py. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { inboxTitle, titlesIn } from '../hooks/reader/asks.ts'
import { inboxItem, listed } from '../hooks/reader/items.ts'
import { itemsIn } from '../hooks/reader/parked.ts'
import { partsIn } from '../hooks/reader/parts.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { queue } from '../hooks/reader/queue.ts'
import { tagOf } from '../hooks/reader/items.ts'
import { specOf } from '../hooks/reader/spec.ts'
import { doneOn, inList, toolsQueue } from '../hooks/reader/tools.ts'
import { RUNNING } from './fixtures.ts'
import { board, must, said } from './kit.tsx'
import { fakeIo, STATE, TOOLS } from './world.ts'

const LONG = 'The dev board drops a tools item whose title wraps onto a second line; the runner still builds it'
const WRAPPED = '1. **The dev board drops a tools item whose title wraps onto a second line; the runner still builds\n'
  + '   it.** *(S · bug)* Found 2026-10-13.\n   More text.\n'
const WORK = '# Tools queue\n\n## Queue (in order)\n\n' + WRAPPED + '2. **A short one.** *(M · feature)* Text.\n'
  + '3. **A title that wraps right before its\n   tag.**\n   *(S · polish)* Text.\n\n'
  + '## Waiting for the maintainer\n\n- **A parked one whose title runs onto\n  its next line.** *(S · bug)* Which way?\n\n## Done\n'
const rows = (items: { title: string; size: string; kind: string }[]) => items.map((i) => [i.title, i.size, i.kind])

test("an item whose title wraps is listed with its whole title on one line, its size and kind", () => {
  expect(rows(listed(WORK.split('## Queue (in order)')[1]!.split('\n## ')[0]!))).toEqual([[LONG, 'S', 'bug'],
    ['A short one', 'M', 'feature'], ['A title that wraps right before its tag', 'S', 'polish']])
})

test("the tools' queue lists it, and counts it", () => {
  const q = toolsQueue(inList(WORK), null)
  expect(q.next.map((i) => [i.n, i.title, i.size])).toEqual([[1, LONG, 'S'], [2, 'A short one', 'M'],
    [3, 'A title that wraps right before its tag', 'S']])
  expect(q.count).toBe(3)
})

test('an item with no tag is listed too, as the runner builds it; one whose title never closes is not', () => {
  expect(rows(listed('1. **No tag yet.** Text.\n2. **Never closes. Text.\n3. **Tagged.** *(S · bug)*\n')))
    .toEqual([['No tag yet', '', ''], ['Tagged', 'S', 'bug']])
})

test("the Queue and the Bugs list a wrapped item too, an inbox item's as well", async () => {
  const main = '# Work\n\n## Queue (in order)\n\n' + WRAPPED + '\n## Bugs (in order)\n\n'
    + '1. **A bug whose title runs onto\n   its next line.** *(S · bug)* Text.\n\n## Done\n'
  const asks = [{ list: 'queue', title: 'An inbox item whose title runs onto its next line', why: 'drop it?' }]
  const io = fakeIo({
    files: { [TOOLS + '/work.md']: WORK, [TOOLS + '/inbox/2-wrapped.item']: '**An inbox item whose title runs onto\n'
      + 'its next line.**\n*(M · behaviour)* Text with **bold** words.\n',
    [STATE + '/groom.json']: JSON.stringify({ at: '2026-10-13T03:10:00', dropped: [], asks }) },
    runs: (argv) => (argv.includes('show') && argv.some((a) => a.endsWith(':WORK.md')) ? main : undefined),
  })
  const q = await queue(io, filesOf(io), null, null)
  expect(rows(q.next)).toEqual([[LONG, 'S', 'bug'], ['An inbox item whose title runs onto its next line', 'M', 'behaviour']])
  expect(q.count).toBe(2)
  expect(rows(q.bugs)).toEqual([['A bug whose title runs onto its next line', 'S', 'bug']])
  expect(q.groom?.asks.map((a) => a.title)).toEqual(['An inbox item whose title runs onto its next line'])   // still asked
})

test("an inbox item is read as the runner puts it in a list: its bold title first, no number", () => {
  expect(inboxItem('**Its title.** *(S · bug)* Text.\n')).toEqual({ title: 'Its title', size: 'S', kind: 'bug' })
  expect(inboxItem('1. **Numbered.** *(S · bug)*\n')).toBeNull()
  expect(inboxItem('- **As a queue line.** *(S · bug)*\n')).toEqual({ title: 'As a queue line', size: 'S', kind: 'bug' })
})

// 2026-10-15: the title 'begins with "- **" is queued' was cut at its own "- **", on the board as in the runner
test('a title holding "- **" after a space is read whole: listed, from the inbox, parked and done', () => {
  const name = 'A title holding "- **" after a space'
  expect(listed(`1. **${name}.** *(S · bug)* x\n`).map((i) => i.title)).toEqual([name])
  expect(inboxItem(`**${name}.** *(S · bug)* x\n`)?.title).toBe(name)
  expect(inboxTitle(`**${name}.** *(S · bug)* x\n`)).toBe(name)
  expect(itemsIn(`- **${name}.** Which way?\n`)).toEqual([{ title: `${name}.`, question: 'Which way?', text: 'Which way?' }])
  expect(doneOn(`# Tools queue\n\n## Done\n\n- **${name}.** *(S · bug)* abc: built.\n`)).toEqual([name])
})

test('a parked item whose title wraps keeps its whole title and its question', () => {
  expect(itemsIn(WORK.split('## Waiting for the maintainer')[1]!.split('\n## ')[0]!))
    .toEqual([{ title: 'A parked one whose title runs onto its next line.', question: 'Which way?', text: '*(S · bug)* Which way?' }])
})

test("the item being built finds its tag as its list reads it: where its title wraps, or after its story", () => {
  expect(tagOf(WORK, LONG)).toEqual({ size: 'S', kind: 'bug' })
  expect(tagOf(WORK, 'A title that wraps right before its tag.')).toEqual({ size: 'S', kind: 'polish' })
  expect(tagOf(WORK, 'Not there')).toBeNull()
  const text = '## Queue (in order)\n\n1. **Its story first.** Then its tag. *(M · behaviour)*\n2. **No tag yet.** Text.\n\n'
    + '## Done\n\nDone today.\n\n- **Shipped.** *(S · bug)* abc1234.\n'
  expect(tagOf(text, 'Its story first')).toEqual({ size: 'M', kind: 'behaviour' })
  expect(tagOf(text, 'No tag yet')).toBeNull()                 // never the next section's
  expect(tagOf(text, 'Shipped')).toEqual({ size: 'S', kind: 'bug' })
})

test("the groom's asks find every title the runner reads, one that runs onto a line with no indent too", () => {
  expect(titlesIn(' (in order)\n\n1. **A title that wraps onto\nan unindented line.** *(S · bug)*\n- **A bullet.** Text.\n'))
    .toEqual(['A title that wraps onto an unindented line', 'A bullet'])
})

test("a wrapped item's own text is found by its title: its spec link and its parts", () => {
  const text = '## Queue (in order)\n\n1. **A big item whose title runs onto\n   its next line.** *(L · feature)* Built in 3 parts.'
    + ' Spec: specs/big.md\n2. **The next one.** *(S · bug)* Spec: specs/other.md\n'
  expect(specOf(TOOLS, text, 'A big item whose title runs onto its next line')).toBe(TOOLS + '/specs/big.md')
  expect(partsIn(text, 'A big item whose title runs onto its next line')?.total).toBe(3)
})

test('an item with no tag shows its title and no " · " where its size and kind go', () => {
  const next = [{ n: 1, title: 'No tag yet', size: '', kind: '', building: false }, ...RUNNING.queue!.next.slice(0, 1)]
  const row = said(must(board({ ...RUNNING, queue: { ...RUNNING.queue!, next } }, 80), 'queue0'))
  expect(row).toMatch(/No tag yet/)
  expect(row).not.toMatch(/·/)
})
