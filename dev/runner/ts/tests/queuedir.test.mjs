// The queue folder's pure parts (runner/ts/queuedir.ts): the first file by the queue rule (the same order as the board's:
// pinned first, the 3-day jump, then S S S M M L from the lane's saved turn), the file it cannot read, the files added since
// the last look. Run: node --test runner/ts/tests/queuedir.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { sameTitle } from '../../../devboard/hooks/reader/items.ts'
import { added, cutWhy, exactNames, firstOf, isReplaced, titleOf, unreadable } from '../queuedir.ts'

const NOW = new Date(2026, 9, 22, 12, 0)
const stamp = (hoursAgo) => {
  const d = new Date(NOW.getTime() - hoursAgo * 3600 * 1000)
  const p = (n) => String(n).padStart(2, '0')
  return `Queued: ${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}
const file = (title, size, ago = 1, extra = '') => ({ name: `${title.toLowerCase().replace(/\W+/g, '-')}.item`,
  text: `**${title}** *(${size} · bug)* Words.\n${extra}${stamp(ago)}\n` })
const FILES = [file('S1', 'S', 10), file('S2', 'S', 9), file('S3', 'S', 8), file('S4', 'S', 7), file('M1', 'M', 6),
  file('M2', 'M', 5), file('M3', 'M', 4), file('L1', 'L', 3), file('L2', 'L', 2)]
const pinned = file('Pinned', 'L', 1, 'Pinned: first\n')
const old = file('Old L', 'L', 73)

const without = (files, ...gone) => files.filter((f) => !gone.includes(f))

test('the first file: pinned first, then the 73-hour-old item, then S S S M M L from the lane\'s turn', () => {
  const files = [...FILES, old, pinned]
  assert.equal(firstOf(files, 0, NOW).title, 'Pinned')
  const rest = without(files, pinned)
  assert.equal(firstOf(rest, 0, NOW).title, 'Old L')
  const plain = without(rest, old)
  assert.deepEqual([0, 1, 2, 3, 4, 5].map((turn) => firstOf(plain, turn, NOW).title), ['S1', 'S1', 'S1', 'M1', 'M1', 'L1'])
})

test('the first file comes with its name, its title and its whole text on one line', () => {
  const first = firstOf([file('A title that\nruns on', 'S')], 0, NOW)
  assert.deepEqual(first, { name: 'a-title-that-runs-on.item', title: 'A title that runs on',
    text: `**A title that runs on** *(S · bug)* Words. ${stamp(1)}` })
})

test('an empty queue or only files it cannot read: no first file', () => {
  assert.equal(firstOf([], 0, NOW), null)
  assert.equal(firstOf([{ name: 'bad.item', text: '**No end *(S · bug)* x' }], 0, NOW), null)
})

test('a file whose bold title never closes is named, whichever place it has; none when each reads', () => {
  assert.equal(unreadable(FILES), '')
  assert.equal(unreadable([FILES[0], { name: 'bad.item', text: '**No end *(S · bug)* x' }, FILES[1]]), 'bad.item')
  assert.equal(unreadable([{ name: 'plain.item', text: 'No bold at all' }]), 'plain.item')
})

test('the files added since the last look: those whose name was not seen', () => {
  assert.deepEqual(added(FILES, FILES.map((f) => f.name)), [])
  assert.deepEqual(added(FILES, FILES.slice(2).map((f) => f.name)).map((f) => titleOf(f.text)), ['S1', 'S2'])
})

test('the title is as written: its full stop and marks kept, a numbered or bulleted first line read too', () => {
  assert.equal(titleOf('**A `quoted` title.** *(S · bug)* x'), 'A `quoted` title.')
  assert.equal(titleOf('- **Bulleted.** *(S · bug)* x'), 'Bulleted.')
  assert.equal(titleOf('1. **Numbered.** *(S · bug)* x'), 'Numbered.')
  assert.equal(titleOf('**No end *(S · bug)* x'), '')
})

// The whys of the 2026-10-24 list, by its sections: the indented line under each item
const whys = (section) => {
  const lines = readFileSync(new URL('../../../notes/cut-items-2026-10-24.md', import.meta.url), 'utf8').split('\n')
  let now = ''
  const out = []
  for (const l of lines) {
    if (l.startsWith('### ')) now = l.slice(4)
    else if (now.startsWith(section) && /^ {2}\S/.test(l)) out.push(l.trim())
  }
  return out
}

test('isReplaced: "not fixed" and "never shipped" stay cut, a leading "fixed" is replaced', () => {
  assert.ok(!isReplaced('not fixed'))
  assert.ok(!isReplaced('never shipped'))
  assert.ok(!isReplaced('cut: not shipped, not fixed'))
  assert.ok(isReplaced('fixed in abc1234'))
})

test('isReplaced sorts the 2026-10-24 list as counted: 54 cut, 74 replaced or merged', () => {
  const cut = whys('Cut')
  const replaced = whys('Replaced')
  assert.equal(cut.length, 54)
  assert.equal(replaced.length, 74)
  assert.deepEqual(cut.filter(isReplaced), [])
  assert.deepEqual(replaced.filter((w) => !isReplaced(w)), [])
  assert.ok(isReplaced('unparked by you'))
  assert.ok(!isReplaced('board polish, not delivery'))
  for (const w of ['passes on main abcdef0: done, no session', 'shipped in abc1234', 'fixed by 45a7ff42f', 'built as fold-indent', 'in abc1234']) {
    assert.ok(isReplaced(w), w)
  }
  for (const w of ['dropped', 'moot: no release check', 'duplicate of "Other"']) {
    assert.ok(!isReplaced(w), w)
  }
})

test('cutWhy puts "cut: " before a why, once', () => {
  assert.equal(cutWhy('board polish'), 'cut: board polish')
  assert.equal(cutWhy('cut: board polish'), 'cut: board polish')
})

const needing = (title, size, needs) => file(title, size, 1, needs.map((n) => `Needs: item ${n} done\n`).join(''))

test('an item whose need is not done is passed over and the next one is picked', () => {
  const files = [needing('Needs x', 'S', ['x']), file('Plain M', 'M', 2)]
  assert.equal(firstOf(files, 0, NOW, new Set()).title, 'Plain M')
})

test('an item whose needs are all done is picked', () => {
  const files = [needing('Needs x', 'S', ['x']), file('Plain M', 'M', 2)]
  assert.equal(firstOf(files, 0, NOW, new Set(['x'])).title, 'Needs x')
})

test('a needed item that is nowhere keeps the item passed over', () => {
  const files = [needing('Needs two', 'S', ['x', 'nowhere']), file('Plain M', 'M', 2)]
  assert.equal(firstOf(files, 0, NOW, new Set(['x'])).title, 'Plain M')
  assert.equal(firstOf([files[0]], 0, NOW, new Set(['x'])), null)
})

test('a title with backticks or ** matches the commit subject a session wrote without them', () => {
  const title = 'Four dead tests go: the 122 s wait and `door_entry`.'
  const subject = 'Four dead tests go: the 122 s wait and door_entry'
  assert.ok(sameTitle(title, subject))
  assert.ok(sameTitle(`**${title}**`, subject))
  assert.ok(!sameTitle(title, 'Another title'))
  assert.deepEqual(exactNames([file(title, 'S')], subject), [file(title, 'S').name])   // queuedir.find, parking
})
