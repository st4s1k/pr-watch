// The tools' work.md as the tools runner changes it (runner/ts/toolswork.ts; run-queue.sh tools-work,
// tools/tools-work.mjs): the first item, its whole text, a line it cannot read, an item done or parked, the Queue taken
// out. Made-up work.md texts, and files in a temp folder for the tool's exit codes. Run:
//   node --test runner/ts/tests/toolswork.test.mjs
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { main } from '../tools/tools-work.mjs'
import { done, first, park, unqueue, unread, whole } from '../toolswork.ts'
import { tempDir } from './tempdir.mjs'

const WORK = `# Tools queue

Intro.

## Queue (in order)

1. **First item.** *(S · feature)* Build the first thing.
   More words.
2. **Second item.** *(M · feature)* Text.

## Done

- **Old.** *(S · bug)* abc1234: before.
`
const NOW = new Date(2026, 9, 23, 9, 5)
const BARE = unqueue(WORK)
const flat = (text) => text.split(/\s+/).join(' ')

// The tool on a work.md of <text>: [its exit status, the file after]
function tool(t, text, how, ...args) {
  const path = join(tempDir(t, 'toolswork'), 'work.md')
  writeFileSync(path, text)
  const status = main([how, path, ...args])
  return [status, readFileSync(path, 'utf8')]
}

test('done moves the item to the end of Done and renumbers the Queue', () => {
  const { text, found } = done(WORK, 'First item.', 'abc1234', 'It works now.', null)
  assert.ok(found)
  assert.ok(text.includes('## Queue (in order)\n\n1. **Second item.** *(M · feature)* Text.\n\n## Done'))
  assert.ok(text.endsWith('- **Old.** *(S · bug)* abc1234: before.\n- **First item.** *(S · feature)* abc1234: It works now.\n'))
})

test('done for an item gone from the Queue still says it is done, and exits 1; with no Queue at all it exits 0', (t) => {
  const [status, text] = tool(t, WORK, 'done', 'Not there', 'abc1234', 'Built anyway.')
  assert.equal(status, 1)
  assert.ok(text.includes('- **Not there** abc1234: Built anyway.'))
  const [bare, after] = tool(t, BARE, 'done', 'First item.', 'abc1234', 'It works now.')
  assert.equal(bare, 0)
  assert.ok(after.trimEnd().endsWith('- **First item.** abc1234: It works now.'), after)
})

test('park puts it under Waiting, made after the Queue, then added to', () => {
  const { text, found } = park(WORK, 'Second item', 'a clash', 'none', null, NOW)
  assert.ok(found)
  assert.match(text, /## Queue \(in order\)\n\n1\. \*\*First item\.\*\*[^#]*\n\n## Waiting for the maintainer\n\n- \*\*Second item\.\*\* /)
  assert.ok(flat(text).includes('- **Second item.** *(M · feature)* Parked by the tools runner on 2026-10-23 09:05: a ' +
    'clash. Nothing was committed. Back into the queue (run-queue.sh queue-add --lane tools) once settled. The item: ' +
    'Text. ## Done'), text)
  const again = park(text, 'First item.', 'no answer', 'tools/first-item', null, NOW).text
  assert.equal(again.split('Parked by the tools runner').length - 1, 2)
  assert.ok(again.includes('## Queue (in order)\n\n## Waiting'))
  assert.ok(flat(again).includes('Its branch: tools/first-item (git log -p origin/main..tools/first-item).'))
})

test('unqueue takes the Queue section out whole and keeps the other sections', () => {
  assert.ok(!BARE.includes('Queue (in order)') && !BARE.includes('Second item'))
  assert.ok(BARE.includes('## Done\n'))
  assert.equal(unqueue(BARE), BARE)                 // again: nothing left to take
})

test("done and park take the item from its file when the Queue has no such item; park writes nothing without one", (t) => {
  const quoted = done(BARE, 'A quoted title', 'abc1234', 'Built.', '**A `quoted` title.** *(M · feature)* Its words.\n')
  assert.ok(quoted.text.trimEnd().endsWith('- **A `quoted` title.** *(M · feature)* abc1234: Built.'), quoted.text)
  const file = '**A queued file.** *(M · feature)* Its words.\n   More words.\n   Queued: 2026-10-22 10:00\n'
  const parked = park(BARE, 'A queued file.', 'a clash', 'tools/a-queued-file', file, NOW).text
  assert.match(flat(parked), /## Waiting for the maintainer - \*\*A queued file\.\*\* \*\(M · feature\)\* Parked by the tools runner on 2026-10-23 09:05: a clash\. Its branch: tools\/a-queued-file .* The item: Its words\. More words\. Queued: 2026-10-22 10:00/)
  assert.ok(parked.indexOf('## Waiting for the maintainer') < parked.indexOf('## Done'))   // no Queue to follow: before Done
  assert.deepEqual(tool(t, BARE, 'park', 'Not anywhere', 'why', 'none', '/no/such/file'), [1, BARE])
  assert.deepEqual(tool(t, WORK, 'park', 'Not there', 'x', 'none'), [1, WORK])
})

test('first skips an item whose title never closes, unread names it; text is the first readable item on one line', () => {
  const text = '## Queue (in order)\n\n1. **No end x\n2. **Second.** *(S · bug)* y\n'
  assert.equal(first(text), 'Second.')
  assert.equal(unread(text), '1. **No end x')
  const parts = '## Queue (in order)\n\n1. **No end x\n2. **Parts.** *(S · bug)* Built in two\n   parts. Part 1 built.\n\n3. **Next.** y\n'
  assert.equal(whole(parts), '2. **Parts.** *(S · bug)* Built in two parts. Part 1 built.')
  assert.equal(whole('## Queue (in order)\n\n## Done\n'), '')
  assert.equal(whole('# Work\n'), '')
})

test('unread names a line outside any item, and nothing when each line is read', () => {
  assert.equal(unread('## Queue (in order)\n\n1. **One.** *(S · bug)* x\n   more\n**Glued.** *(S · bug)* y\n'), '**Glued.** *(S · bug)* y')
  assert.equal(unread('## Queue (in order)\n\n- **Bullet.** x\n'), '- **Bullet.** x')
  assert.equal(unread(WORK), '')
  assert.equal(unread('# Work\n'), '')
})

test('done and park pass an item whose title never closes and keep a line glued under theirs', () => {
  const text = '## Queue (in order)\n\n1. **No end x\n2. **Second.** *(S · bug)* y\n   more\n- **Glued y\n\n## Done\n'
  assert.ok(done(text, 'Second.', 'abc1234', 'Built.', null).text.includes(
    '## Queue (in order)\n\n1. **No end x\n- **Glued y\n\n## Done\n\n- **Second.** *(S · bug)* abc1234: Built.\n'))
  assert.ok(park(text, 'Second', 'a clash', 'none', null, NOW).text.includes(
    '## Queue (in order)\n\n1. **No end x\n- **Glued y\n\n## Waiting for the maintainer\n'))
  const one = '## Queue (in order)\n\n1. **One.** *(S · bug)* x\n- **Glued y\n2. **Two.** *(S · bug)* z\n'
  assert.equal(done(one, 'One.', 'abc1234', 'Built.', null).text.split('## Done')[0],
    '## Queue (in order)\n\n- **Glued y\n1. **Two.** *(S · bug)* z\n\n')
})

test('a title holding a bold mark after a space is read whole and done; the Done line wrapped at 120', () => {
  // 2026-10-15: the title 'begins with "- **" is queued' was cut at its own "- **"; the runner could not find it to put
  // it under Done, and built it again
  const name = 'An inbox item whose first line begins with "- **" is queued, its "- " dropped, instead of refused.'
  const text = `## Queue (in order)\n\n1. **${name}** *(S · behaviour)* x\n2. **Next.** *(S · bug)* y\n\n## Done\n`
  assert.equal(first(text), name)
  const after = done(text, name, 'abc1234', 'Built. ' + 'Many words of what it did. '.repeat(6), null).text
  assert.ok(after.includes('## Queue (in order)\n\n1. **Next.** *(S · bug)* y\n\n## Done\n\n'))
  assert.ok(flat(after).includes(`- **${name}** *(S · behaviour)* abc1234: Built.`))
  const lines = after.split('## Done\n\n')[1].trimEnd().split('\n')
  assert.ok(lines.length > 1 && lines.every((l) => l.length <= 120) && lines.slice(1).every((l) => l.startsWith('  ')), lines)
})
