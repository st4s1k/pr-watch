// How many items each queue card shows: a dropdown in its title line, before its ▲ ▼ ("4 ▾": 4, 6, 8, 10, all, the
// tools' too: no "fit" since their queue sits under their In flight); ▲ ▼ only when items are hidden, the scroll by
// the rows shown; the pick kept across a reload of the board.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, QueueItem } from '../hooks/model.ts'
import { FILL, FIRST_PICKS, listOf, picksOf, rowsFor } from '../hooks/lists.ts'
import { BUGS_BUILDING, LONG, RUNNING, TOOLS_HELD } from './fixtures.ts'
const items = (n: number, word = 'Item'): QueueItem[] =>
  Array.from({ length: n }, (_, i) => ({ n: i + 1, title: word + ' ' + (i + 1), size: 'S', kind: 'polish', building: false }))
const TWENTY: BoardData = { ...LONG, queue: { ...LONG.queue!, next: items(20), count: 20 } }
const toolsWith = (n: number): BoardData => ({ ...RUNNING, tools: { ...TOOLS_HELD, queue: { ...TOOLS_HELD.queue!, next: items(n, 'Tools item'), count: n } } })
test('a pick\'s rows; a kept pick that is no choice of its card goes back to the first', () => {
  expect([rowsFor('4', 20), rowsFor('10', 3), rowsFor('all', 20), rowsFor('all', 0), rowsFor('fit', 20), rowsFor('x', 20)])
    .toEqual([4, 10, 20, 0, 4, 4])
  expect([rowsFor(FILL, 40, 7), rowsFor('6', 40, 7), rowsFor('all', 40, 7)]).toEqual([7, 6, 40])   // Released's FILL: the rows it fills
  expect(picksOf({ queue: '6', bugs: 'fit', tools: 'all' })).toEqual({ ...FIRST_PICKS, queue: '6', tools: 'all' })
  expect(picksOf({ queue: '8', tools: 'fit' })).toEqual({ ...FIRST_PICKS, queue: '8' })    // "fit" kept from before: 4
  expect(picksOf({ released: '6', queueParked: 'all' })).toEqual({ ...FIRST_PICKS, released: '6', queueParked: 'all' })
  expect([FIRST_PICKS.released, picksOf({ released: '3' }).released]).toEqual([FILL, FILL])   // Released's own: it fills its room
  expect([picksOf(null), picksOf('8'), picksOf({ queue: 6 })]).toEqual([FIRST_PICKS, FIRST_PICKS, FIRST_PICKS])
  expect([listOf('queue'), listOf('tools-title'), listOf('bugs-edge'), listOf('released'), listOf('flight'), listOf('bg-main')])
    .toEqual(['queue', 'tools', 'bugs', 'released', null, null])
})
