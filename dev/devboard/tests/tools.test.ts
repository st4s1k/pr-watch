// The dev tools' own list and their item in flight, in one fold at the very bottom of the board, "DEV TOOLS": folded to
// one line at first; a click on it opens it: their lane, their In flight (Build, Check, Merge, Live) over their Queue,
// then their Done (toolsdone.test.ts); the item named, never a branch.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { journeyShape, nowAt } from '../hooks/journey.ts'
import { textOf } from '../hooks/layout.ts'
import { RUNNING, SHIPPING, TOOLS_BUILDING, TOOLS_HELD } from './fixtures.ts'
import { blocks, board, clickTitle, drawBoard, find, findAll, fits, has, isCard, keyOf, labels, must, opened, said, stubs, texts } from './kit.tsx'

const WITH = { ...SHIPPING, tools: TOOLS_BUILDING }

test('folded at first: one line at the very bottom, below Sessions and the log, what is built and how many wait', () => {
  for (const ui of [{}, { sessions: true, log: true }]) expect(blocks(board(WITH, 140, ui)).map(keyOf).at(-1)).toBe('devtools')
  const b = board(WITH, 140)
  expect(said(must(b, 'devtools-h'))).toMatch(/^▸ DEV TOOLS  building: Tools card and Tools in flight on the dev board +6 waiting *$/)
  expect(labels(b, 'devtools-h')).toEqual([])
  expect([find(b, 'tools-flight'), find(b, 'tools')]).toEqual([undefined, undefined])
  expect(blocks(must(b, 'main')).map(keyOf)).toEqual(['flight', 'queue', 'bug-flight', 'bugs'])
  expect(said(must(board({ ...SHIPPING, tools: TOOLS_HELD }, 80), 'devtools-h'))).toMatch(/^▸ DEV TOOLS  waits to merge: Tools card.*… +6 waiting *$/)   // the title cut, never the count
  expect(said(must(board(SHIPPING, 95), 'devtools-h'))).toMatch(/^▸ DEV TOOLS  nothing builds +0 waiting *$/)
})

test('open: their In flight over their Queue, each as wide as the fold, wide or narrow', () => {
  for (const cols of [140, 95]) {
    const b = board(WITH, cols, { tools: true })
    expect(said(must(b, 'devtools-h'))).toMatch(/^▾ DEV TOOLS  building/)
    expect(blocks(must(b, 'devtools')).map((c) => [keyOf(c), c.props?.width]))
      .toEqual([['devtools-words', cols - 4], ['tools-flight', cols - 4], ['tools', cols - 4], ['done', cols - 4]])
    expect(find(b, 'row-tools')).toBeUndefined()
  }
})

test('their Queue: its first row the item being built, in the running blue, the rest numbered from 1', () => {
  const { tree, moving } = drawBoard(WITH, 140, { tools: true })
  const card = must(tree, 'tools')
  expect(texts(card).slice(0, 3).join('|')).toBe('▾ |QUEUE|  1 building · 6 waiting')
  expect(findAll(must(card, 'tools0'), 'Raster').map((r) => r.props?.key)).toEqual(['spin-tools', 'shine-tools'])
  expect(moving.find((m) => m.key === 'shine-tools')?.draw).toMatchObject({ kind: 'shimmer', live: true })
  expect(said(must(card, 'tools1'))).toMatch(/^ 1  Tools item 2 +S · polish *$/)
  expect(texts(must(board(SHIPPING, 95, { tools: true }), 'tools')).join('|')).toBe("▾ |QUEUE|work.md's queue is empty.")
})

test('their In flight names the work.md item, its size and kind and its stage, never a branch; a line per stage narrow', () => {
  const { tree, moving } = drawBoard(WITH, 95, { tools: true })
  const card = must(tree, 'tools-flight')
  expect(isCard(card)).toBe(true)
  expect(texts(must(card, 'tf-h')).slice(0, 2)).toEqual(['▾ ', 'IN FLIGHT'])
  expect(said(must(card, 'tf-title'))).toBe('Tools card and Tools in flight on the dev board')
  expect(said(must(card, 'tf-meta'))).toBe('M · feature   building since 00:14 · 12 min')
  expect(texts(tree).join('|')).not.toMatch(/tools-batch1|batch|dev-dev/)
  expect(said(must(card, 'st-tools-Build'))).toBe(' Build   12 min          the reader and the cards')   // its spinner is a Raster
  expect(said(must(card, 'st-tools-Check'))).toBe('◌ Check   –               tests and the type check')
  expect(moving.find((m) => m.key === 'spin-tools-build')?.draw).toEqual({ kind: 'spin' })
  expect(moving.find((m) => m.key === 'journey-tools')?.draw).toMatchObject({ kind: 'journey', live: true })
  expect(drawBoard(WITH, 140).moving.filter((m) => /tools/.test(m.key))).toEqual([])        // folded: nothing of it moves
  const wide = must(board(WITH, 140, { tools: true }), 'tf-stages')                         // wide: a card per stage
  expect(blocks(wide).map((c) => [keyOf(c), c.props?.width])).toEqual(['Build', 'Check', 'Merge', 'Live'].map((x) => ['st-tools-' + x, 32]))
})

test('built in a cloud session: its build says so, its meta line links the session\'s page', () => {
  const link = 'https://claude.ai/code/session_01abc'
  const flight = { ...TOOLS_BUILDING.flight!, note: 'building in the cloud', link }
  fits(board({ ...RUNNING, tools: { ...TOOLS_BUILDING, flight } }, 60, { tools: true }), 60)   // narrow: cut, as any line
  for (const cols of [95, 140]) {
    const b = board({ ...RUNNING, tools: { ...TOOLS_BUILDING, flight } }, cols, { tools: true })
    fits(b, cols)
    const meta = must(must(b, 'tools-flight'), 'tf-meta')
    expect(said(meta)).toBe('M · feature   building since 00:14 · 12 min   cloud session')
    expect(findAll(meta, 'Link').map((l) => [textOf(l), l.props?.href])).toEqual([['cloud session', link]])
  }
  const plain = must(must(board(WITH, 95, { tools: true }), 'tools-flight'), 'tf-meta')   // no link: no words for it
  expect(said(plain)).toBe('M · feature   building since 00:14 · 12 min')
})

test('a stage that waits for the maintainer is held: its mark, its words, now at its start; nothing moves', () => {
  const { tree, moving } = drawBoard({ ...RUNNING, tools: TOOLS_HELD }, 95, { tools: true })
  const card = must(tree, 'tools-flight')
  expect(said(must(card, 'st-tools-Build'))).toBe('✓ Build   40 min          built')
  expect(said(must(card, 'st-tools-Merge'))).toBe('‖ Merge   –               waits for the layout switch')
  expect(said(must(card, 'tf-meta'))).toBe('M · feature   waits to merge since 01:02 · 3 min')
  const shape = journeyShape(TOOLS_HELD.flight!.stages, 100)
  expect([shape[nowAt(shape)!]?.stage, shape[nowAt(shape)!]?.role, shape[nowAt(shape)! - 1]?.role]).toEqual([2, 'track', 'gap'])
  expect(moving.filter((m) => /tools/.test(m.key))).toEqual([])
  expect(texts(must(tree, 'tools')).slice(0, 4).join('|')).toBe('▾ |QUEUE|  6 waiting| 1  ')
})

test('nothing in flight: their In flight card says so, their Queue under it', () => {
  const b = board(SHIPPING, 140, { tools: true })
  expect(isCard(must(b, 'tools-flight'))).toBe(true)
  expect(texts(must(b, 'tools-flight')).join('|')).toBe('▾ |IN FLIGHT|  work.md|Nothing builds now.')
  expect(blocks(must(b, 'devtools')).map(keyOf)).toEqual(['devtools-words', 'tools-flight', 'tools', 'done'])
})

test('a click on its line opens it, another folds it; its list scrolls with its ▲ ▼ like the others, once it holds more than it shows', async ($, on) => {
  stubs(on, [WITH])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'tools-flight' })).toBeUndefined()
  await clickTitle(ui, 'devtools-title')
  await has(ui, 'work.md, built by the tools runner')
  expect(await ui.find({ type: 'Text', text: 'Tools item 5' })).toBeUndefined()   // 4 of 7 show, as on any queue
  await ui.press({ key: 't-down' })
  await has(ui, 'Tools item 5')
  await clickTitle(ui, 'devtools-edge')                                          // its top border folds it too
  expect(await ui.find({ key: 'tools-flight' })).toBeUndefined()
})

test('a paused build\'s In flight says "paused · N min built", not the time since it began', () => {
  const flight = { ...WITH.tools!.flight!, built: 22 }
  const card = must(board({ ...WITH, tools: { ...WITH.tools!, flight } }, 95, { tools: true }), 'tools-flight')
  expect(said(must(card, 'tf-meta'))).toBe('M · feature   paused · 22 min built')
})
