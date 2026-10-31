// The board reads an item file as the runner does (runner/ts/queuefile.ts): an item whose title runs onto its next line
// is listed with its whole title on one line, its size and kind, in the tools' queue, the Queue and the Bugs alike
// (2026-10-13: three tools items wrapped at 116 columns were missing from the board, while the runner built them).
// The runner's own count of the same text: test_items.py. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { inboxTitle } from '../hooks/reader/asks.ts'
import { inboxItem } from '../hooks/reader/items.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { RUNNING } from './fixtures.ts'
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

test('an item with no tag is read too, as the runner builds it; one whose title never closes is not', () => {
  expect(inboxItem('**No tag yet.** Text.\n')).toEqual({ title: 'No tag yet', size: '', kind: '' })
  expect(inboxItem('**Never closes. Text.\n')).toBeNull()
})

// 2026-10-15: the title 'begins with "- **" is queued' was cut at its own "- **", on the board as in the runner
test('a title holding "- **" after a space is read whole', () => {
  const name = 'A title holding "- **" after a space'
  expect(inboxItem(`**${name}.** *(S · bug)* x\n`)?.title).toBe(name)
  expect(inboxTitle(`**${name}.** *(S · bug)* x\n`)).toBe(name)
})

