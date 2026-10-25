// How many items each queue card shows: a dropdown in its title line, before its ▲ ▼ ("4 ▾": 4, 6, 8, 10, all, the
// tools' too: no "fit" since their queue sits under their In flight); ▲ ▼ only when items are hidden, the scroll by
// the rows shown; the pick kept across a reload of the board.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, QueueItem } from '../hooks/model.ts'
import { drawnRows } from '../hooks/fit.ts'
import { place, type Node } from '../hooks/layout.ts'
import { FILL, FIRST_PICKS, listOf, picksOf, rowsFor } from '../hooks/lists.ts'
import { BUGS_BUILDING, LONG, RUNNING, TOOLS_HELD } from './fixtures.ts'
import { board, blocks, click, drawBoard, drawn, edge, face, find, fits, must, opened, pick, said, start, stubs, titleLine as line } from './kit.tsx'

const items = (n: number, word = 'Item'): QueueItem[] =>
  Array.from({ length: n }, (_, i) => ({ n: i + 1, title: word + ' ' + (i + 1), size: 'S', kind: 'polish', building: false }))
const TWENTY: BoardData = { ...LONG, queue: { ...LONG.queue!, next: items(20), count: 20 } }
const toolsWith = (n: number): BoardData => ({ ...RUNNING, tools: { ...TOOLS_HELD, queue: { ...TOOLS_HELD.queue!, next: items(n, 'Tools item'), count: n } } })
const rowsIn = (tree: Node, list: string) => blocks(must(tree, list + '-rows')).length
const select = (tree: Node, list: string) => must(tree, 'rows-' + list)

test('each queue card has a dropdown in its title line, before its ▲ ▼: 4, 6, 8, 10, all; the tools\' the same, no fit', () => {
  const b = board({ ...TWENTY, tools: toolsWith(9).tools }, 140, { tools: true })
  const head = must(b, 'queue-head')
  expect(line(head)).toMatch(/^▾ QUEUE  20 waiting +4 ▾  \[ ▲ \] \[ ▼ \]$/)          // the counts on the title line (2026-10-25)
  expect(said(must(b, 'queue-about'))).toBe('1–4 of 20')
  expect(line(head).length).toBe(must(b, 'queue').props?.width as number - 4)
  expect([face(select(b, 'queue')), face(select(b, 'bugs')), face(select(b, 'tools'))]).toEqual(['4 ▾', '4 ▾', '4 ▾'])
  const values = (list: string) => drawBoard({ ...TWENTY, tools: toolsWith(9).tools }, 140, { tools: true, open: 'rows-' + list })
    .list?.options.map((o) => o.value)
  expect([values('queue'), values('bugs'), values('tools')]).toEqual([['4', '6', '8', '10', 'all'], ['4', '6', '8', '10', 'all'],
    ['4', '6', '8', '10', 'all']])
  expect(line(must(board(RUNNING, 140), 'queue-head'))).toMatch(/^▾ QUEUE  3 waiting +4 ▾$/)   // nothing hidden: no ▲ ▼
  for (const cols of [60, 80, 95, 110, 140]) {
    for (const picks of [{}, { queue: 'all', bugs: '10', tools: '6', released: 'all', done: '6' }]) fits(board({ ...TWENTY, tools: toolsWith(9).tools }, cols, { tools: true, picks }), cols)
  }
})

test('the tools\' queue shows 4 at first, wide or narrow, as many as picked, as tall as what it shows', () => {
  for (const cols of [140, 95]) {
    const b = board(toolsWith(9), cols, { tools: true })
    expect([rowsIn(b, 'tools'), drawnRows(b).tools, !!find(b, 't-down')]).toEqual([4, 4, true])
    expect(place(b, cols, 'tools')!.height).toBe(4 + 4)         // the border, the title, the line under it, the rows
  }
  const eight = board(toolsWith(9), 140, { tools: true, picks: { tools: '8' } })
  expect([rowsIn(eight, 'tools'), drawnRows(eight).tools]).toEqual([8, 8])
  const all = board({ ...RUNNING, tools: TOOLS_HELD }, 140, { tools: true, picks: { tools: 'all' } })
  expect([rowsIn(all, 'tools'), !!find(all, 't-up'), !!find(all, 't-down')]).toEqual([6, false, false])   // no blank rows
})

test('6 on Queue shows 6 and scrolls by them; all shows every item and no ▲ ▼', async ($, on) => {
  expect(rowsIn(board(TWENTY, 140, { picks: { queue: '6' } }), 'queue')).toBe(6)
  const all = board(TWENTY, 140, { picks: { queue: 'all' } })
  expect([rowsIn(all, 'queue'), !!find(all, 'q-down')]).toEqual([20, false])
  stubs(on, [TWENTY])
  const ui = await opened($, 140)
  await pick(ui, 'rows-queue', '6')
  expect(await drawn(ui, 'queue')).toMatch(/ 1 +Item 1 .* 6 +Item 6 +S · polish$/)
  await ui.press({ key: 'q-down' })                                                 // a page: the 6 it shows
  expect(await drawn(ui, 'queue')).toMatch(/ 7 +Item 7 .*12 +Item 12 +S · polish$/)
  await ui.key({ key: 'pagedown', in: 'hit-queue' })
  expect(await drawn(ui, 'queue')).toMatch(/13 +Item 13 .*18 +Item 18 +S · polish$/)
  await ui.key({ key: 'down', in: 'hit-queue' })
  expect(await drawn(ui, 'queue')).toMatch(/14 +Item 14 .*19 +Item 19 +S · polish$/)
})

test('a click on a queue card\'s edge under its title line selects it, as a click on its rows does', async ($, on) => {
  stubs(on, [TWENTY])
  const ui = await opened($, 140)
  await click(ui, 'queue-edge')                                                     // its side, by its rows
  expect(await edge(ui, 'queue')).toBe('#93a5ff')
  await click(ui, 'bugs-edge')
  expect([await edge(ui, 'queue'), await edge(ui, 'bugs')]).toEqual([undefined, '#93a5ff'])
  await click(ui, 'queue')
  expect([await edge(ui, 'queue'), await edge(ui, 'bugs')]).toEqual(['#93a5ff', undefined])
})

test('Queue and Bugs each end at their own height: no blank rows in either', () => {
  const b = board({ ...TWENTY, bugs: { ...BUGS_BUILDING, queue: { ...BUGS_BUILDING.queue!, next: items(9, 'Bug'), count: 9 } } }, 140,
    { picks: { queue: 'all' } })
  const queues = [...blocks(must(b, 'group-features-in')), ...blocks(must(b, 'group-bugs-in'))].filter((c) => ['w-queue', 'w-bugs'].includes(String(c.props?.key)))
  expect(queues.map((c) => c.props?.flexDirection)).toEqual(['column', 'column'])          // a column each:
  expect(queues.map((c) => blocks(c)[0]?.props?.flexGrow)).toEqual([undefined, undefined])   // the card in it does not stretch
  expect([place(b, 140, 'queue')!.height, place(b, 140, 'bugs')!.height]).toEqual([3 + 20, 4 + 4])
})

test('a pick is kept in $.state at once, and read back as the board starts again', async ($, on) => {
  const kept: unknown[] = []
  const read: unknown[] = []
  on('state.set', ($, e, next) => {
    if (e.key === 'rows') kept.push(e.value)
    return next(e)
  })
  on('state.get', async ($, e, next) => {
    const answer = await next(e)
    if (e.key === 'rows') read.push(answer)
    return answer
  })
  stubs(on, [TWENTY])
  const ui = await opened($, 140)
  await pick(ui, 'rows-queue', '8')
  await pick(ui, 'rows-bugs', 'all')
  expect(kept).toEqual([{ ...FIRST_PICKS, queue: '8' }, { ...FIRST_PICKS, queue: '8', bugs: 'all' }])
  expect(await drawn(ui, 'queue')).toMatch(/ 8 +Item 8 +S · polish$/)
  await start($)                                                                    // a reload's session.start reads back what was kept
  expect(read.at(-1)).toMatchObject({ value: { value: { queue: '8', bugs: 'all', tools: '4', released: '', done: '4' } } })
  expect(await drawn(ui, 'queue')).toMatch(/ 8 +Item 8 +S · polish$/)
})

test('a board started afresh (a reload) shows the picks kept in $.state', async ($, on) => {
  on('state.get', ($, e, next) => (e.key === 'rows' ? { value: { value: { queue: '6', bugs: 'gone' }, version: 1 } } : next(e)) as never)
  stubs(on, [TWENTY])
  const ui = await opened($, 140)
  expect(await drawn(ui, 'queue')).toMatch(/ 1 +Item 1 .* 6 +Item 6 +S · polish$/)
  const tree = (await ui.drawn()) as unknown as Node
  expect([face(must(tree, 'rows-queue')), face(must(tree, 'rows-bugs'))]).toEqual(['6 ▾', '4 ▾'])   // no choice: the first
})

test('a pick\'s rows; a kept pick that is no choice of its card goes back to the first', () => {
  expect([rowsFor('4', 20), rowsFor('10', 3), rowsFor('all', 20), rowsFor('all', 0), rowsFor('fit', 20), rowsFor('x', 20)])
    .toEqual([4, 10, 20, 0, 4, 4])
  expect([rowsFor(FILL, 40, 7), rowsFor('6', 40, 7), rowsFor('all', 40, 7)]).toEqual([7, 6, 40])   // Released's FILL: the rows it fills
  expect(picksOf({ queue: '6', bugs: 'fit', tools: 'all' })).toEqual({ ...FIRST_PICKS, queue: '6', tools: 'all' })
  expect(picksOf({ queue: '8', tools: 'fit' })).toEqual({ ...FIRST_PICKS, queue: '8' })    // "fit" kept from before: 4
  expect(picksOf({ released: '6', done: 'all' })).toEqual({ ...FIRST_PICKS, released: '6', done: 'all' })
  expect([FIRST_PICKS.released, picksOf({ released: '3' }).released]).toEqual([FILL, FILL])   // Released's own: it fills its room
  expect([picksOf(null), picksOf('8'), picksOf({ queue: 6 })]).toEqual([FIRST_PICKS, FIRST_PICKS, FIRST_PICKS])
  expect([listOf('queue'), listOf('tools-title'), listOf('bugs-edge'), listOf('released'), listOf('flight'), listOf('bg-main')])
    .toEqual(['queue', 'tools', 'bugs', 'released', null, null])
})
