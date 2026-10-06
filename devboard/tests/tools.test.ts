// The tools' own queue and its item in flight: the Tools card beside Queue and Bugs, the Tools in flight card at
// the bottom with its stages Build, Check, Merge and Live.
import { expect, test } from 'claude-code/testing'
import { journeyShape, nowAt } from '../hooks/journey.ts'
import { RUNNING, SHIPPING, TOOLS_BUILDING, TOOLS_HELD } from './fixtures.ts'
import { blocks, board, drawBoard, find, findAll, has, isCard, keyOf, must, opened, said, stubs, texts } from './kit.tsx'

const WITH = { ...SHIPPING, tools: TOOLS_BUILDING }

test('wide: Tools beside Queue and Bugs, a third each; its first row the item being built, in the running blue', () => {
  const { tree, moving } = drawBoard(WITH, 140)
  expect(blocks(must(tree, 'row-queues')).map((c) => [keyOf(c), c.props?.width])).toEqual([['queue', 46], ['bugs', 46], ['tools', 46]])
  const card = must(tree, 'tools')
  expect(texts(card).slice(0, 2).join('|')).toBe('TOOLS|  1 building · 6 waiting')
  expect(findAll(must(card, 'tools0'), 'Raster').map((r) => r.props?.key)).toEqual(['spin-tools', 'shine-tools'])
  expect(moving.find((m) => m.key === 'shine-tools')?.draw).toMatchObject({ kind: 'shimmer', live: true })
  expect(said(must(card, 'tools1'))).toMatch(/^ 1  Tools item 2 +S · polish *$/)
})

test('narrow: Tools under Bugs; with nothing queued it says so', () => {
  const order = blocks(board(WITH, 95)).map(keyOf)
  expect(order.indexOf('tools')).toBe(order.indexOf('bugs') + 1)
  expect(texts(must(board(SHIPPING, 95), 'tools')).join('|')).toBe("TOOLS|work.md's queue is empty.")
})

test('Tools in flight: at the bottom over Sessions, the item, its branch, its journey and a line per stage', () => {
  const { tree, moving } = drawBoard(WITH, 140)
  const order = blocks(tree).map(keyOf)
  expect(order.slice(-2)).toEqual(['tools-flight', 'sessions'])
  const card = must(tree, 'tools-flight')
  expect(isCard(card)).toBe(true)
  expect(said(must(card, 'tf-title'))).toBe('Tools card and Tools in flight on the dev board')
  expect(said(must(card, 'tf-meta'))).toBe('M · feature    tools-batch1    this stage since 00:14 · 12 min')
  expect(said(must(card, 'st-tools-Build'))).toBe(' Build   12 min          the reader and the cards')   // its spinner is a Raster
  expect(said(must(card, 'st-tools-Check'))).toBe('◌ Check   –               tests and the type check')
  expect(said(must(card, 'st-tools-Live'))).toBe("◌ Live    –               after /reload-plugins or the runner's restart")
  expect(moving.find((m) => m.key === 'spin-tools-build')?.draw).toEqual({ kind: 'spin' })
  expect(moving.find((m) => m.key === 'journey-tools')?.draw).toMatchObject({ kind: 'journey', live: true })
})

test('a stage that waits for the maintainer is held: its mark, its words, the tick at its start; nothing moves', () => {
  const { tree, moving } = drawBoard({ ...RUNNING, tools: TOOLS_HELD }, 140)
  const card = must(tree, 'tools-flight')
  expect(said(must(card, 'st-tools-Build'))).toBe('✓ Build   40 min          built')
  expect(said(must(card, 'st-tools-Merge'))).toBe('‖ Merge   –               waits for the layout switch')
  const shape = journeyShape(TOOLS_HELD.flight!.stages, 100)
  expect(shape[nowAt(shape)!]?.stage).toBe(2)
  expect(moving.filter((m) => /tools/.test(m.key))).toEqual([])
  expect(texts(must(tree, 'tools')).slice(0, 3).join('|')).toBe('TOOLS|  6 waiting| 1  ')                 // no row is being built
})

test('nothing in flight: one line, no card', () => {
  const line = must(board(SHIPPING, 140), 'tools-flight')
  expect(isCard(line)).toBe(false)
  expect(said(line)).toBe('TOOLS IN FLIGHT  nothing builds now')
  expect(find(board(SHIPPING, 140), 'tf-title')).toBeUndefined()
})

test('the Tools list scrolls with its ▲ ▼ like the others', async ($, on) => {
  stubs(on, [WITH])
  const ui = await opened($, 140)
  await ui.press({ key: 't-down' })
  await has(ui, 'Tools item 5')
  await has(ui, /^Tools in flight$|^TOOLS IN FLIGHT$/)
})
