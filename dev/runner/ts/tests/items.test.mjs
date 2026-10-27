// The board and the runner read a list's items the same: the board's reader (devboard/hooks/reader/items.ts) and the
// runner's queuefile.ts count the same items in the same text, with the same titles and tags, a title that runs onto
// its next line included (2026-10-13: three tools items wrapped at 116 columns were missing from the board, while the
// runner built them). Run:
//   node --test runner/ts/tests/items.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { blocks, itemOf, NUMBERED } from '../../../devboard/hooks/reader/items.ts'
import { bounds, read, TAG, title } from '../queuefile.ts'

const WORK = `# Tools queue

## Queue (in order)

1. **The dev board drops a tools item whose title wraps onto a second line; the runner still builds
   it.** *(S · bug)* Found 2026-10-13.
   More text.
2. **A short one.** *(M · feature)* Text.
3. **A title that wraps right before its
   tag.**
   *(S · polish)* Text.
4. **No tag yet.** Text.
5. **Its story first.** Then its tag. *(M · behaviour)*
6. **A title holding "- **" after a space.** *(S · behaviour)* Its closing ** follows no space.

## Done
`

test("the board counts the runner's items with their titles and tags", () => {
  const { items } = read(WORK, 'queue')
  const [start, end] = bounds(WORK, 'queue')
  const board = blocks(WORK.slice(start, end), NUMBERED).map(itemOf).filter((i) => i !== null)
  assert.equal(board.length, items.length)
  assert.deepEqual(board.map((i) => i.title), items.map((b) => title(b).replace(/\.+$/, '')))
  assert.deepEqual(board.map((i) => [i.size, i.kind]), items.map((b) => {
    const m = TAG.exec(b.join(' '))
    return m ? [m[1], m[2]] : ['', '']
  }))
  assert.equal(board[0].title, 'The dev board drops a tools item whose title wraps onto a second line; the runner still builds it')
  assert.equal(board[5].title, 'A title holding "- **" after a space')
})
