// The dev tools' own list and their item in flight, in one fold at the very bottom of the board, "DEV TOOLS": folded to
// one line by default; open, their In flight (Build, Check, Merge, Live) beside their Queue; the item named, never a
// branch.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { journeyShape, nowAt } from '../hooks/journey.ts'
import { RUNNING, SHIPPING, TOOLS_BUILDING, TOOLS_HELD } from './fixtures.ts'
import { blocks, board, drawBoard, find, findAll, has, isCard, keyOf, labels, must, opened, said, stubs, texts } from './kit.tsx'

const WITH = { ...SHIPPING, tools: TOOLS_BUILDING }

test('folded by default: one line at the very bottom, below Sessions and the log, what is built and how many wait', () => {
  for (const ui of [{}, { sessions: true, log: true }]) expect(blocks(board(WITH, 140, ui)).map(keyOf).at(-1)).toBe('tools-all')
  const b = board(WITH, 140)
  expect(said(must(b, 'tools-fold'))).toMatch(/^DEV TOOLS  building: Tools card and Tools in flight on the dev board +6 waiting *$/)
  expect(labels(b, 'tools-fold')).toEqual(['Show'])
  expect([find(b, 'tools-flight'), find(b, 'tools')]).toEqual([undefined, undefined])
  expect(blocks(must(b, 'row-queues')).map((c) => [keyOf(c), c.props?.width])).toEqual([['queue', 69], ['bugs', 70]])
  expect(said(must(board({ ...SHIPPING, tools: TOOLS_HELD }, 95), 'tools-fold'))).toMatch(/^DEV TOOLS  waits to merge: Tools card.*… +6 waiting *$/)   // the title cut, never the count
  expect(said(must(board(SHIPPING, 95), 'tools-fold'))).toMatch(/^DEV TOOLS  nothing builds +0 waiting *$/)
})

test('open, wide: their In flight beside their Queue; narrow, one over the other', () => {
  const b = board(WITH, 140, { tools: true })
  expect(labels(b, 'tools-fold')).toEqual(['Hide'])
  expect(blocks(must(b, 'row-tools')).map((c) => [keyOf(c), c.props?.width, blocks(c).map(keyOf)]))
    .toEqual([['tools-left', 67, ['tools-flight']], ['tools-right', 68, ['tools']]])   // inside their card; neither stretches
  expect(blocks(must(board(WITH, 95, { tools: true }), 'tools-card')).map(keyOf)).toEqual(['tools-fold', 'tools-flight', 'tools'])
})

test('their Queue: its first row the item being built, in the running blue, the rest numbered from 1', () => {
  const { tree, moving } = drawBoard(WITH, 140, { tools: true })
  const card = must(tree, 'tools')
  expect(texts(card).slice(0, 2).join('|')).toBe('QUEUE|  1 building · 6 waiting')
  expect(findAll(must(card, 'tools0'), 'Raster').map((r) => r.props?.key)).toEqual(['spin-tools', 'shine-tools'])
  expect(moving.find((m) => m.key === 'shine-tools')?.draw).toMatchObject({ kind: 'shimmer', live: true })
  expect(said(must(card, 'tools1'))).toMatch(/^ 1  Tools item 2 +S · polish *$/)
  expect(texts(must(board(SHIPPING, 95, { tools: true }), 'tools')).join('|')).toBe("QUEUE|work.md's queue is empty.")
})

test('their In flight names the work.md item, its size and kind and its stage, never a branch; a line per stage', () => {
  const { tree, moving } = drawBoard(WITH, 140, { tools: true })
  const card = must(tree, 'tools-flight')
  expect(isCard(card)).toBe(true)
  expect(texts(must(card, 'tf-h'))[0]).toBe('IN FLIGHT')
  expect(said(must(card, 'tf-title'))).toBe('Tools card and Tools in flight on the dev board')
  expect(said(must(card, 'tf-meta'))).toBe('M · feature   building since 00:14 · 12 min')
  expect(texts(tree).join('|')).not.toMatch(/tools-batch1|batch|dev-dev/)
  expect(said(must(card, 'st-tools-Build'))).toBe(' Build   12 min          the reader and the cards')   // its spinner is a Raster
  expect(said(must(card, 'st-tools-Check'))).toBe('◌ Check   –               tests and the type check')
  expect(moving.find((m) => m.key === 'spin-tools-build')?.draw).toEqual({ kind: 'spin' })
  expect(moving.find((m) => m.key === 'journey-tools')?.draw).toMatchObject({ kind: 'journey', live: true })
  expect(drawBoard(WITH, 140).moving.filter((m) => /tools/.test(m.key))).toEqual([])        // folded: nothing of it moves
})

test('a stage that waits for the maintainer is held: its mark, its words, the tick at its start; nothing moves', () => {
  const { tree, moving } = drawBoard({ ...RUNNING, tools: TOOLS_HELD }, 140, { tools: true })
  const card = must(tree, 'tools-flight')
  expect(said(must(card, 'st-tools-Build'))).toBe('✓ Build   40 min          built')
  expect(said(must(card, 'st-tools-Merge'))).toBe('‖ Merge   –               waits for the layout switch')
  expect(said(must(card, 'tf-meta'))).toBe('M · feature   waits to merge since 01:02 · 3 min')
  const shape = journeyShape(TOOLS_HELD.flight!.stages, 100)
  expect(shape[nowAt(shape)!]?.stage).toBe(2)
  expect(moving.filter((m) => /tools/.test(m.key))).toEqual([])
  expect(texts(must(tree, 'tools')).slice(0, 3).join('|')).toBe('QUEUE|  6 waiting| 1  ')
})

test('nothing in flight: the open fold says so in one line', () => {
  const line = must(board(SHIPPING, 140, { tools: true }), 'tools-flight')
  expect(isCard(line)).toBe(false)
  expect(said(line)).toBe('IN FLIGHT  nothing builds now')
})

test('Show opens it, Hide folds it; its list scrolls with its ▲ ▼ like the others, once it holds more than it shows', async ($, on) => {
  stubs(on, [WITH])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'tools-flight' })).toBeUndefined()
  await ui.press({ key: 'tools-fold-b' })
  await has(ui, 'work.md, built by the tools runner')
  expect(await ui.find({ key: 't-down' })).toBeUndefined()                     // at "fit" all 7 show: no ▲ ▼
  await ui.select({ plugin: 'devboard', key: 'rows-tools', value: '4' })
  await ui.press({ key: 't-down' })
  await has(ui, 'Tools item 5')
  await ui.press({ key: 'tools-fold-b' })
  expect(await ui.find({ key: 'tools-flight' })).toBeUndefined()
})
