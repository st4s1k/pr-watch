// What node still reads of an item's title (devboard/hooks/reader/item.ts's titleOf, items.ts's sameTitle): the title as
// written, and a commit subject that names it without its marks. The pick of the first item, the files it cannot read and
// the whys that say "replaced" are Rust's, with their tests (board-window/tests/queue.rs and tests/queuedir.rs).
// Run: node --test runner/ts/tests/queuedir.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { titleOf } from '../../../devboard/hooks/reader/item.ts'
import { sameTitle } from '../../../devboard/hooks/reader/items.ts'

test('the title is as written: its full stop and marks kept, a numbered or bulleted first line read too', () => {
  assert.equal(titleOf('**A `quoted` title.** *(S · bug)* x'), 'A `quoted` title.')
  assert.equal(titleOf('- **Bulleted.** *(S · bug)* x'), 'Bulleted.')
  assert.equal(titleOf('1. **Numbered.** *(S · bug)* x'), 'Numbered.')
  assert.equal(titleOf('**No end *(S · bug)* x'), '')
})

test('a title with backticks or ** matches the commit subject a session wrote without them', () => {
  const title = 'Four dead tests go: the 122 s wait and `door_entry`.'
  const subject = 'Four dead tests go: the 122 s wait and door_entry'
  assert.ok(sameTitle(title, subject))
  assert.ok(sameTitle(`**${title}**`, subject))
  assert.ok(!sameTitle(title, 'Another title'))
})
