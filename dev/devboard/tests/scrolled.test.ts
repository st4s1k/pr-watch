// A hit layer over a block the pane scrolled partly away starts at the block's first row in view, so it ends at the
// block's bottom and what lies below takes its own clicks (scrolled.ts); unscrolled, nothing changes.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { asNode, height, inFlow, place, type Node } from '../hooks/layout.ts'
import { layerTop, scrolled } from '../hooks/ui/scrolled.ts'
import { RUNNING } from './fixtures.ts'
import { board, findAll, must, opened, scrollTo, stubs } from './kit.tsx'

const layer = (key: string): Node => ({ type: 'Box', props: { key: 'hl-' + key, position: 'absolute', top: 0 } })
const lines = (key: string, n: number) => Array.from({ length: n }, (_, i): Node => ({ type: 'Text', props: { key: key + i }, children: ['x'] }))
const column = (key: string, n: number, more = {}): Node =>
  ({ type: 'Box', props: { key, flexDirection: 'column', ...more }, children: [layer(key), ...lines(key, n)] })
const topOf = (tree: Node, key: string) => must(tree, 'hl-' + key).props?.top

test('a block\'s layer starts at its first row in view: 0 below the window\'s top, the rows scrolled away inside it, all above it', () => {
  expect(layerTop(5, 10, 8)).toBe(0)
  expect(layerTop(13, 10, 8)).toBe(3)
  expect(layerTop(30, 10, 8)).toBe(8)
})

test('a column beside a taller one is as tall as their row; a block that grows takes its column\'s spare rows', () => {
  const row: Node = { type: 'Box', props: { key: 'row', flexDirection: 'row' }, children: [layer('row'), column('tall', 6), column('short', 2)] }
  expect(['row', 'tall', 'short'].map((k) => topOf(scrolled(row, 4), k))).toEqual([4, 4, 4])
  const col: Node = { type: 'Box', props: { key: 'col', flexDirection: 'column', height: 10 }, children: [column('a', 2), column('b', 2, { flexGrow: 1 })] }
  expect(['a', 'b'].map((k) => topOf(scrolled(col, 7), k))).toEqual([2, 5])
})

test('on the board: a card scrolled partly away, its layers from its first row in view; the cards below it untouched', () => {
  const tree = board(RUNNING, 140)
  expect(scrolled(tree, 0)).toBe(tree)                                       // unscrolled: the same tree
  const flight = place(tree, 140, 'w-flight')!
  const queue = place(tree, 140, 'w-queue')!
  const rows = place(tree, 140, 'queue-rows')!
  const at = (offset: number) => scrolled(tree, offset)
  expect(topOf(at(flight.top + 3), 'flight')).toBe(3)
  expect(topOf(at(flight.top + 3), 'queue-edge')).toBe(0)
  expect(topOf(at(queue.top + 1), 'queue-edge')).toBe(1)
  expect(topOf(at(queue.top + 1), 'queue')).toBe(0)                          // its rows, under its border and title line
  expect(topOf(at(rows.top + 2), 'queue')).toBe(2)
  expect(topOf(at(queue.top + 1), 'flight')).toBe(flight.height)            // all above the window: no layer left
  expect(topOf(at(queue.top + 1), 'bg-board')).toBe(queue.top + 1)                          // the board's own, under them
})

test('the pane draws them for its own scroll, the room above the board counted', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  const top = async (key: string) => (await ui.find({ key: 'hl-' + key }))?.props.top
  expect([await top('bg-root'), await top('flight')]).toEqual([0, 0])
  const drawnBoard = inFlow(must(asNode(await ui.drawn()), 'pad'))[0]!
  const offset = 1 + place(drawnBoard, 136, 'w-flight')!.top + 2               // the line above the board, 2 of In flight
  await scrollTo(ui, offset)
  expect([await top('bg-root'), await top('bg-board'), await top('flight')]).toEqual([offset, offset - 1, 2])
  await scrollTo(ui, 0)
  expect([await top('bg-root'), await top('flight')]).toEqual([0, 0])
})

test('at every offset, back and forth, each layer starts where it does on the board laid out afresh', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  const layers = (n: Node) => findAll(n, 'Box').filter((b) => String(b.props?.key).startsWith('hl-')).map((b) => [b.props?.key, b.props?.top])
  const drawnBoard = inFlow(must(asNode(await ui.drawn()), 'pad'))[0]!
  const rows = height(drawnBoard) + 2
  for (const offset of [...Array.from({ length: 40 }, (_, i) => i), 33, 2, 39, 0]) {
    await scrollTo(ui, offset)
    const pad = must(asNode(await ui.drawn()), 'pad')
    expect([offset, layers(inFlow(pad)[0]!)]).toEqual([offset, layers(scrolled(drawnBoard, offset - 1))])
    expect([offset, topOf(asNode(await ui.drawn()), 'bg-root')]).toEqual([offset, layerTop(offset, 0, rows)])
  }
})

test('a layer that holds its rows is told how many are above the window: its Client gets skip as its top', () => {
  const rows = [{ title: 'a' }, { title: 'b' }, { title: 'c' }]
  const holds: Node = { type: 'Box', props: { key: 'hl-held', position: 'absolute', top: 0 },
    children: [{ type: 'Client', props: { key: 'hit-held', module: '../rowhit.tsx', props: { rows } } }] }
  const col: Node = { type: 'Box', props: { key: 'held', flexDirection: 'column' }, children: [holds, ...lines('held', 6)] }
  const client = (tree: Node) => must(must(tree, 'hl-held'), 'hit-held').props?.props
  expect(client(scrolled(col, 2))).toEqual({ rows, skip: 2 })
  expect(must(scrolled(col, 2), 'hl-held').props?.top).toBe(2)
})
