// The one order of every list (reader/order.ts): the turns over size, the kinds, the 3-day jump, the pins (a title
// with quotes in it too), Placed last. The groom's moves and a new item's place on it: runner/ts/tests/groomtool.test.mjs.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { order, rank } from '../hooks/reader/order.ts'

const NOW = new Date(2026, 9, 21, 12, 0)
const stamp = (hours: number) => {
  const at = new Date(NOW.getTime() - hours * 3600 * 1000)
  const p = (n: number) => String(n).padStart(2, '0')
  return `   Queued: ${at.getFullYear()}-${p(at.getMonth() + 1)}-${p(at.getDate())} ${p(at.getHours())}:${p(at.getMinutes())}`
}
const item = (n: number, title: string, tag: string, more = '') => [`${n}. **${title}.** *(${tag})* Text.` + (more ? ' ' + more : ''), '   More.']
const titles = (blocks: string[][], turn = 0) => order(blocks, turn, NOW).map((i) => /\*\*(.*?)\.?\*\*/.exec(blocks[i]![0]!)![1])

test('turns from 0 give S S S M M L S M L', () => {
  const blocks = [item(1, 'L1', 'L · feature'), item(2, 'M1', 'M · feature'), item(3, 'S1', 'S · feature'), item(4, 'S2', 'S · feature'),
    item(5, 'M2', 'M · feature'), item(6, 'S3', 'S · feature'), item(7, 'L2', 'L · feature'), item(8, 'S4', 'S · feature'),
    item(9, 'M3', 'M · feature')]
  expect(titles(blocks)).toEqual(['S1', 'S2', 'S3', 'M1', 'M2', 'L1', 'S4', 'M3', 'L2'])
})

test('the turn starts where the list says', () => {
  const blocks = [item(1, 'S1', 'S · feature'), item(2, 'M1', 'M · feature'), item(3, 'L1', 'L · feature')]
  expect(titles(blocks, 3)).toEqual(['M1', 'L1', 'S1'])
  expect(titles(blocks, 5)).toEqual(['L1', 'S1', 'M1'])
  expect(titles(blocks, 6)).toEqual(['S1', 'M1', 'L1'])
})

test('an empty size passes its turn to the next', () => {
  const blocks = [item(1, 'L1', 'L · feature'), item(2, 'S1', 'S · feature'), item(3, 'S2', 'S · feature'), item(4, 'S3', 'S · feature'),
    item(5, 'L2', 'L · feature'), item(6, 'S4', 'S · feature')]
  expect(titles(blocks)).toEqual(['S1', 'S2', 'S3', 'L1', 'L2', 'S4'])
})

test("XL takes L's turn", () => {
  const blocks = [item(1, 'XL1', 'XL · feature'), item(2, 'S1', 'S · feature'), item(3, 'L1', 'L · feature'), item(4, 'M1', 'M · feature')]
  expect(titles(blocks, 4)).toEqual(['M1', 'L1', 'S1', 'XL1'])
})

test('in a size the kind decides, then the oldest Queued, the move-outs last', () => {
  const blocks = [['1. **Move-out: a part.** *(S · bug)* Text.'], item(2, 'Polish', 'S · polish'),
    item(3, 'Feature new', 'S · feature').concat([stamp(1)]), item(4, 'Bug', 'S · bug').concat([stamp(30)]),
    item(5, 'Feature old', 'S · feature').concat([stamp(50)])]
  expect(titles(blocks)).toEqual(['Bug', 'Feature old', 'Feature new', 'Polish', 'Move-out: a part'])
})

test('an unknown kind builds after polish in its size, and queue-add can rank it', () => {
  const blocks = [item(1, 'Weird', 'S · weird'), item(2, 'Polish', 'S · polish'), item(3, 'Bug', 'S · bug'), item(4, 'Other M', 'M · zzz')]
  expect(titles(blocks)).toEqual(['Bug', 'Polish', 'Weird', 'Other M'])
  expect(rank('**T** *(S · weird)* x')).toEqual([false, 6])
  expect(rank('**T** *(S · Two words)* x')).toEqual(null)
})

test('a parity item sorts after a bug and before a behaviour of the same size', () => {
  const blocks = [item(1, 'Behaviour', 'S · behaviour'), item(2, 'Parity', 'S · parity'), item(3, 'Bug', 'S · bug')]
  expect(titles(blocks)).toEqual(['Bug', 'Parity', 'Behaviour'])
})

test('Pinned first stays over the turns and a 3-day item', () => {
  const old = [stamp(100)]
  const blocks = [item(1, 'Old', 'L · feature').concat(old), item(2, 'Here', 'M · feature', 'Pinned: after the foundation.').concat(old),
    item(3, 'Pin', 'XL · feature', 'Pinned: first.'), item(4, 'S1', 'S · feature')]
  expect(titles(blocks)).toEqual(['Pin', 'Old', 'Here', 'S1'])
})

test('an item queued 73 hours ago goes right after the pinned ones, 71 does not', () => {
  const pinned = item(1, 'Pinned', 'S · polish', 'Pinned: first.')
  const small = [item(2, 'S1', 'S · bug'), item(3, 'S2', 'S · bug')]
  expect(titles([...small, item(4, 'Big', 'L · feature').concat([stamp(73)]), pinned])).toEqual(['Pinned', 'Big', 'S1', 'S2'])
  expect(titles([...small, item(4, 'Big', 'L · feature').concat([stamp(71)]), pinned])).toEqual(['Pinned', 'S1', 'S2', 'Big'])
  expect(titles([item(2, 'S1', 'S · bug'), item(4, 'Big', 'L · feature').concat([stamp(80)]),
    item(5, 'Bigger', 'M · feature').concat([stamp(100)])])).toEqual(['Bigger', 'Big', 'S1'])
})

test('an item pinned after another goes right after it, and stays where it is when that one is gone', () => {
  const blocks = [item(1, 'M feature', 'M · feature'), item(2, 'Follower', 'L · behaviour', 'Pinned: right after "M feature".'),
    item(3, 'S behaviour', 'S · behaviour'), item(4, 'Second', 'XL · docs', 'Pinned: after "M feature"'),
    item(5, 'Orphan', 'XL · feature', 'Pinned: right after "Not in the list"'), item(6, 'S polish', 'S · polish')]
  expect(titles(blocks)).toEqual(['S behaviour', 'S polish', 'Orphan', 'M feature', 'Follower', 'Second'])
})

test('other pins and untagged items stay where they are', () => {
  const blocks = [item(1, 'S polish', 'S · polish'), item(2, 'Pinned L', 'L · behaviour', 'Pinned: first, until it is built.'),
    item(3, 'Here', 'XL · feature', 'Pinned: after the foundation.'), item(4, 'S behaviour', 'S · behaviour'),
    ['5. **No tag.** Text.'], item(6, 'M feature', 'M · feature')]
  expect(titles(blocks)).toEqual(['Pinned L', 'S behaviour', 'Here', 'S polish', 'No tag', 'M feature'])
})

// Placed last (the maintainer, 2026-10-22: "I'd rather you not pin stuff to the bottom of the queue (any queue) but
// just move it there, so that if it stays too long our priority algo saves it from starvation")
const last = (block: string[], line = '   Placed: last (the maintainer, 2026-10-22)') => block.concat([line])

test('an item placed last sorts after a move-out and an untagged item; "Pinned: last" reads the same', () => {
  for (const line of ['   Placed: last (the maintainer, 2026-10-22)', '   Pinned: last (the maintainer, 2026-10-22: "move it")']) {
    const blocks = [last(item(1, 'Last bug', 'S · bug'), line), ['2. **Move-out: a part.** *(M · bug)* Text.'], ['3. **No tag.** Text.'],
      item(4, 'S feature', 'S · feature')]
    expect(titles(blocks)).toEqual(['S feature', 'No tag', 'Move-out: a part', 'Last bug'])
  }
  const named = [item(1, 'An item is "Placed: last": it sorts after every other', 'S · behaviour'), item(2, 'M feature', 'M · feature')]
  expect(titles(named)).toEqual(['An item is "Placed: last": it sorts after every other', 'M feature'])   // its words only
})

test('an item placed last queued 73 hours ago goes right after the pinned ones, 71 hours ago it stays last', () => {
  const pinned = item(1, 'Pinned', 'S · polish', 'Pinned: first.')
  expect(titles([pinned, last(item(2, 'Old last', 'L · feature').concat([stamp(73)])), item(3, 'S1', 'S · bug')]))
    .toEqual(['Pinned', 'Old last', 'S1'])
  expect(titles([pinned, last(item(2, 'Old last', 'L · feature').concat([stamp(71)])), item(3, 'S1', 'S · bug')]))
    .toEqual(['Pinned', 'S1', 'Old last'])
})

test('two items placed last keep the order they came in, whatever their size and kind', () => {
  const small = last(item(1, 'Last S', 'S · bug'))
  const large = last(item(2, 'Last L', 'L · polish'))
  const rest = [item(3, 'M', 'M · feature'), item(4, 'S', 'S · feature')]
  expect(titles([small, large, ...rest])).toEqual(['S', 'M', 'Last S', 'Last L'])
  expect(titles([large, small, ...rest])).toEqual(['S', 'M', 'Last L', 'Last S'])
})

test('a pin names an item whose title has quotes in it, straight or curly, its start or all of it', () => {
  const where = `"Where it is" for a teammate's PR you review: Map › on its card`
  const blocks = [item(1, 'Chain head', 'S · feature', `Pinned: right after ""Where it is" for a teammate's PR you review"`),
    item(2, where, 'M · feature'), item(3, 'S1', 'S · bug'), item(4, 'Second', 'S · docs', `Pinned: after “${where}.”`),
    item(5, 'S2', 'S · bug')]
  expect(titles(blocks)).toEqual(['S1', 'S2', where, 'Chain head', 'Second'])
})

test('a pin with a quoted note after its title still names that title', () => {
  const blocks = [item(1, 'Follower', 'S · docs', 'Pinned: right after "Plain title" (re-pinned by the groom 2026-10-22: it was ahead of "S1")'),
    item(2, 'Plain title', 'M · feature'), item(3, 'S1', 'S · bug')]
  expect(titles(blocks)).toEqual(['S1', 'Plain title', 'Follower'])
})

test('an S docs item queued last goes right after the pinned ones; an M docs item keeps its turn', () => {
  const blocks = [item(1, 'S1', 'S · feature'), item(2, 'P', 'S · feature', 'Pinned: first'), item(3, 'M1', 'M · docs'),
    item(4, 'D1', 'S · docs').concat([stamp(2)]), item(5, 'D0', 'S · docs').concat([stamp(5)])]
  expect(titles(blocks)).toEqual(['P', 'D0', 'D1', 'S1', 'M1'])
})
