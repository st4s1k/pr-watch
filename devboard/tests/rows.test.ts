// How many items each queue card shows: a dropdown in its title line, before its ▲ ▼ ("4 ▾": 4, 6, 8, 10, all; the
// tools' also "fit", as tall as their In flight card beside it, at first); ▲ ▼ only when items are hidden, the scroll
// by the rows shown; the pick kept across a reload of the board.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, QueueItem } from '../hooks/model.ts'
import { drawnRows } from '../hooks/fit.ts'
import { inFlow, place, selectFace, type Node } from '../hooks/layout.ts'
import { FIRST_PICKS, listOf, picksOf, rowsFor } from '../hooks/lists.ts'
import { BUGS_BUILDING, LONG, RUNNING, TOOLS_HELD } from './fixtures.ts'
import { board, blocks, click, drawn, edge, find, fits, must, opened, said, start, stubs } from './kit.tsx'

const items = (n: number, word = 'Item'): QueueItem[] =>
  Array.from({ length: n }, (_, i) => ({ n: i + 1, title: word + ' ' + (i + 1), size: 'S', kind: 'polish', building: false }))
const TWENTY: BoardData = { ...LONG, queue: { ...LONG.queue!, next: items(20), count: 20 } }
const toolsWith = (n: number): BoardData => ({ ...RUNNING, tools: { ...TOOLS_HELD, queue: { ...TOOLS_HELD.queue!, next: items(n, 'Tools item'), count: n } } })
const rowsIn = (tree: Node, list: string) => blocks(must(tree, list + '-rows')).length
const select = (tree: Node, list: string) => must(tree, 'rows-' + list)
// A title line as the terminal lays it: its parts one column apart, the words padded to their room
const line = (head: Node) => inFlow(head).map((k) => (k.type === 'Select' ? selectFace(k) : k.type === 'Button' ? '[ ' + k.props?.label + ' ]'
  : said(k).padEnd(Number(k.props?.width)))).join(' ')

test('each queue card has a dropdown in its title line, before its ▲ ▼: 4, 6, 8, 10, all; the tools\' also fit', () => {
  const b = board({ ...TWENTY, tools: toolsWith(9).tools }, 140, { tools: true })
  const head = must(b, 'queue-head')
  expect(line(head)).toMatch(/^QUEUE  20 waiting +4 ▾  \[ ▲ \] \[ ▼ \]$/)            // agreed: "...waiting   4 ▾  [ ▲ ] [ ▼ ]"
  expect(line(head).length).toBe(must(b, 'queue').props?.width as number - 4)
  expect([selectFace(select(b, 'queue')), selectFace(select(b, 'bugs')), selectFace(select(b, 'tools'))]).toEqual(['4 ▾', '4 ▾', 'fit ▾'])
  const values = (list: string) => (select(b, list).props?.options as { value: string }[]).map((o) => o.value)
  expect([values('queue'), values('bugs'), values('tools')]).toEqual([['4', '6', '8', '10', 'all'], ['4', '6', '8', '10', 'all'],
    ['4', '6', '8', '10', 'all', 'fit']])
  expect(line(must(board(RUNNING, 140), 'queue-head'))).toMatch(/^QUEUE  3 waiting +4 ▾$/)   // nothing hidden: no ▲ ▼
  for (const cols of [60, 80, 95, 110, 140]) {
    for (const picks of [{}, { queue: 'all', bugs: '10', tools: '6' }]) fits(board({ ...TWENTY, tools: toolsWith(9).tools }, cols, { tools: true, picks }), cols)
  }
})

test('fit: beside an In flight 8 lines tall the tools\' queue shows 7 rows, both cards end level; 6 items show whole, no ▲ ▼', () => {
  const b = board(toolsWith(9), 140, { tools: true })
  const flight = place(b, 140, 'tools-flight')!
  expect(flight.height).toBe(8 + 2)                                                 // 8 lines inside its border
  expect([rowsIn(b, 'tools'), drawnRows(b).tools, !!find(b, 't-down')]).toEqual([7, 7, true])
  expect(place(b, 140, 'tools')!.height).toBe(flight.height)
  const six = board({ ...RUNNING, tools: TOOLS_HELD }, 140, { tools: true })
  expect([rowsIn(six, 'tools'), !!find(six, 't-up'), !!find(six, 't-down')]).toEqual([6, false, false])   // no blank rows
  expect(place(six, 140, 'tools')!.height).toBe(3 + 6)
  const idle = board({ ...toolsWith(9), tools: { ...toolsWith(9).tools!, flight: null } }, 140, { tools: true })
  expect(rowsIn(idle, 'tools')).toBe(4)                                             // nothing in flight, one line: never fewer than 4
})

test('narrow (one over the other), fit shows 4', () => {
  const b = board(toolsWith(9), 95, { tools: true })
  expect([rowsIn(b, 'tools'), drawnRows(b).tools, !!find(b, 't-down')]).toEqual([4, 4, true])
})

test('6 on Queue shows 6 and scrolls by them; all shows every item and no ▲ ▼', async ($, on) => {
  expect(rowsIn(board(TWENTY, 140, { picks: { queue: '6' } }), 'queue')).toBe(6)
  const all = board(TWENTY, 140, { picks: { queue: 'all' } })
  expect([rowsIn(all, 'queue'), !!find(all, 'q-down')]).toEqual([20, false])
  stubs(on, [TWENTY])
  const ui = await opened($, 140)
  await ui.select({ plugin: 'devboard', key: 'rows-queue', value: '6' })
  expect(await drawn(ui, 'queue')).toMatch(/ 1 +Item 1 .* 6 +Item 6 +S · polish$/)
  await ui.press({ key: 'q-down' })                                                 // a page: the 6 it shows
  expect(await drawn(ui, 'queue')).toMatch(/ 7 +Item 7 .*12 +Item 12 +S · polish$/)
  await ui.key({ key: 'pagedown', in: 'hit-queue' })
  expect(await drawn(ui, 'queue')).toMatch(/13 +Item 13 .*18 +Item 18 +S · polish$/)
  await ui.key({ key: 'down', in: 'hit-queue' })
  expect(await drawn(ui, 'queue')).toMatch(/14 +Item 14 .*19 +Item 19 +S · polish$/)
})

test('a click on a queue card\'s title words or its edge selects it, as a click on its rows does', async ($, on) => {
  stubs(on, [TWENTY])
  const ui = await opened($, 140)
  await click(ui, 'queue-title')
  expect(await edge(ui, 'queue')).toBe('#93a5ff')
  await click(ui, 'bugs-title')
  expect([await edge(ui, 'queue'), await edge(ui, 'bugs')]).toEqual([undefined, '#93a5ff'])
  await click(ui, 'queue-edge')
  expect([await edge(ui, 'queue'), await edge(ui, 'bugs')]).toEqual(['#93a5ff', undefined])
})

test('Queue and Bugs in the left column each end at their own height: no blank rows in either', () => {
  const b = board({ ...TWENTY, bugs: { ...BUGS_BUILDING, queue: { ...BUGS_BUILDING.queue!, next: items(9, 'Bug'), count: 9 } } }, 140,
    { picks: { queue: 'all' } })
  const queues = blocks(must(b, 'main')).filter((c) => ['w-queue', 'w-bugs'].includes(String(c.props?.key)))
  expect(queues.map((c) => c.props?.flexDirection)).toEqual(['column', 'column'])          // a column each:
  expect(queues.map((c) => blocks(c)[0]?.props?.flexGrow)).toEqual([undefined, undefined])   // the card in it does not stretch
  expect([place(b, 140, 'queue')!.height, place(b, 140, 'bugs')!.height]).toEqual([3 + 20, 3 + 4])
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
  await ui.select({ plugin: 'devboard', key: 'rows-queue', value: '8' })
  await ui.select({ plugin: 'devboard', key: 'rows-bugs', value: 'all' })
  expect(kept).toEqual([{ queue: '8', bugs: '4', tools: 'fit' }, { queue: '8', bugs: 'all', tools: 'fit' }])
  expect(await drawn(ui, 'queue')).toMatch(/ 8 +Item 8 +S · polish$/)
  await start($)                                                                    // a reload's session.start reads back what was kept
  expect(read.at(-1)).toMatchObject({ value: { value: { queue: '8', bugs: 'all', tools: 'fit' } } })
  expect(await drawn(ui, 'queue')).toMatch(/ 8 +Item 8 +S · polish$/)
})

test('a board started afresh (a reload) shows the picks kept in $.state', async ($, on) => {
  on('state.get', ($, e, next) => (e.key === 'rows' ? { value: { value: { queue: '6', bugs: 'gone' }, version: 1 } } : next(e)) as never)
  stubs(on, [TWENTY])
  const ui = await opened($, 140)
  expect(await drawn(ui, 'queue')).toMatch(/ 1 +Item 1 .* 6 +Item 6 +S · polish$/)
  const tree = (await ui.drawn()) as unknown as Node
  expect([selectFace(must(tree, 'rows-queue')), selectFace(must(tree, 'rows-bugs'))]).toEqual(['6 ▾', '4 ▾'])   // no choice: the first
})

test('a pick\'s rows; a kept pick that is no choice of its card goes back to the first', () => {
  expect([rowsFor('4', 20), rowsFor('10', 3), rowsFor('all', 20), rowsFor('all', 0), rowsFor('fit', 20, 7), rowsFor('fit', 20), rowsFor('x', 20)])
    .toEqual([4, 10, 20, 0, 7, 4, 4])
  expect(picksOf({ queue: '6', bugs: 'fit', tools: 'all' })).toEqual({ queue: '6', bugs: '4', tools: 'all' })
  expect([picksOf(null), picksOf('8'), picksOf({ queue: 6 })]).toEqual([FIRST_PICKS, FIRST_PICKS, FIRST_PICKS])
  expect([listOf('queue'), listOf('tools-title'), listOf('bugs-edge'), listOf('released'), listOf('flight'), listOf('bg-main')])
    .toEqual(['queue', 'tools', 'bugs', 'released', null, null])
})
