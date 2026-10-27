// The board reads an item file as the runner does (runner/ts/queuefile.ts): an item whose title runs onto its next line
// is listed with its whole title on one line, its size and kind, in the tools' queue, the Queue and the Bugs alike
// (2026-10-13: three tools items wrapped at 116 columns were missing from the board, while the runner built them).
// The runner's own count of the same text: test_items.py. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { inboxTitle } from '../hooks/reader/asks.ts'
import { inboxItem, tagOf } from '../hooks/reader/items.ts'
import { partsIn } from '../hooks/reader/parts.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { queue } from '../hooks/reader/queue.ts'
import { specOf } from '../hooks/reader/spec.ts'
import { tools } from '../hooks/reader/tools.ts'
import { RUNNING } from './fixtures.ts'
import { board, must, said } from './kit.tsx'
import { fakeIo, STATE, TOOLS } from './world.ts'

const LONG = 'The dev board drops a tools item whose title wraps onto a second line; the runner still builds it'
const WRAPPED = '**The dev board drops a tools item whose title wraps onto a second line; the runner still builds\n'
  + '   it.** *(S · bug)* Found 2026-10-13.\n   More text.\n'
const TAGGED_LATE = '**A title that wraps right before its\n   tag.**\n   *(S · polish)* Text.\n'
const QUEUE = TOOLS + '/queue/'
const rows = (items: { title: string; size: string; kind: string }[]) => items.map((i) => [i.title, i.size, i.kind])

test("an item whose title wraps is read with its whole title on one line, its size and kind", () => {
  expect(rows([inboxItem(WRAPPED)!, inboxItem(TAGGED_LATE)!])).toEqual([[LONG, 'S', 'bug'], ['A title that wraps right before its tag', 'S', 'polish']])
})

test("the tools' queue lists it, and counts it", async () => {
  const files = { [QUEUE + 'tools/a-wrapped.item']: WRAPPED, [QUEUE + 'tools/b-short.item']: '**A short one.** *(M · feature)* Text.\n',
    [QUEUE + 'tools/c-late.item']: TAGGED_LATE }
  const io = fakeIo({ files })
  const q = (await tools(io, filesOf(io), [], [])).queue
  expect(q.next.map((i) => [i.n, i.title, i.size])).toEqual([[1, LONG, 'S'],
    [2, 'A title that wraps right before its tag', 'S'], [3, 'A short one', 'M']])
  expect(q.count).toBe(3)
})

test('an item with no tag is read too, as the runner builds it; one whose title never closes is not', () => {
  expect(inboxItem('**No tag yet.** Text.\n')).toEqual({ title: 'No tag yet', size: '', kind: '' })
  expect(inboxItem('**Never closes. Text.\n')).toBeNull()
})

test("the Queue and the Bugs list a wrapped item too, and the groom's ask about it stays", async () => {
  const asks = [{ list: 'queue', title: 'An item whose title runs onto its next line', why: 'drop it?' }]
  const io = fakeIo({
    files: { [QUEUE + 'app/a.item']: WRAPPED, [QUEUE + 'app/b.item']: '**An item whose title runs onto\nits next line.**\n*(M · behaviour)* Text with **bold** words.\n',
      [QUEUE + 'bugs/a.item']: '**A bug whose title runs onto\n   its next line.** *(S · bug)* Text.\n',
      [STATE + '/groom.json']: JSON.stringify({ at: '2026-10-13T03:10:00', dropped: [], asks }) },
  })
  const q = await queue(io, filesOf(io), null, null)
  expect(rows(q.next)).toEqual([[LONG, 'S', 'bug'], ['An item whose title runs onto its next line', 'M', 'behaviour']])
  expect(q.count).toBe(2)
  expect(rows(q.bugs)).toEqual([['A bug whose title runs onto its next line', 'S', 'bug']])
  expect(q.groom?.asks.map((a) => a.title)).toEqual(['An item whose title runs onto its next line'])   // still asked
})

test("an item file is read as the runner puts it in a list: its bold title first, no number", () => {
  expect(inboxItem('**Its title.** *(S · bug)* Text.\n')).toEqual({ title: 'Its title', size: 'S', kind: 'bug' })
  expect(inboxItem('1. **Numbered.** *(S · bug)*\n')).toBeNull()
  expect(inboxItem('- **As a queue line.** *(S · bug)*\n')).toEqual({ title: 'As a queue line', size: 'S', kind: 'bug' })
})

// 2026-10-15: the title 'begins with "- **" is queued' was cut at its own "- **", on the board as in the runner
test('a title holding "- **" after a space is read whole', () => {
  const name = 'A title holding "- **" after a space'
  expect(inboxItem(`**${name}.** *(S · bug)* x\n`)?.title).toBe(name)
  expect(inboxTitle(`**${name}.** *(S · bug)* x\n`)).toBe(name)
})

test("the runner's list reader finds a tag where the title wraps, or after the story", () => {
  const text = '## Queue (in order)\n\n1. **Its story first.** Then its tag. *(M · behaviour)*\n2. **No tag yet.** Text.\n\n'
    + '## Done\n\nDone today.\n\n- **Shipped.** *(S · bug)* abc1234.\n'
  expect(tagOf(text, 'Its story first')).toEqual({ size: 'M', kind: 'behaviour' })
  expect(tagOf(text, 'No tag yet')).toBeNull()                 // never the next section's
  expect(tagOf(text, 'Shipped')).toEqual({ size: 'S', kind: 'bug' })
})

test("a wrapped item's own text is found by its title: its spec link and its parts", () => {
  const text = '**A big item whose title runs onto\n   its next line.** *(L · feature)* Built in 3 parts.'
    + ' Spec: specs/big.md\n'
  expect(specOf(TOOLS, text, 'A big item whose title runs onto its next line')).toBe(TOOLS + '/specs/big.md')
  expect(partsIn(text, 'A big item whose title runs onto its next line')?.total).toBe(3)
})

test('an item with no tag shows its title and no " · " where its size and kind go', () => {
  const next = [{ n: 1, title: 'No tag yet', size: '', kind: '', building: false }, ...RUNNING.queue!.next.slice(0, 1)]
  const row = said(must(board({ ...RUNNING, queue: { ...RUNNING.queue!, next } }, 80), 'queue0'))
  expect(row).toMatch(/No tag yet/)
  expect(row).not.toMatch(/·/)
})
