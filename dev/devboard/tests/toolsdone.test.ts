// What the tools runner delivered today, on the Dev tools card: "Last done <title> · 15:30" on their In flight card,
// their Done under their Queue (today's items, newest first, each its time and commit), "3 done today" in the fold's
// head. Nothing done today: no line, no count, and a Done that says so.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Tools } from '../hooks/model.ts'
import { SHIPPING, TOOLS_BUILDING, TOOLS_DONE as DONE } from './fixtures.ts'
import { blocks, board, click, clickTitle, edge, find, has, keyOf, must, opened, said, stubs, texts } from './kit.tsx'

const withTools = (t: Tools): BoardData => ({ ...SHIPPING, tools: t })
const IDLE = withTools({ ...TOOLS_BUILDING, flight: null, done: DONE })
const BUILDING = withTools({ ...TOOLS_BUILDING, done: DONE })
const NONE = withTools({ ...TOOLS_BUILDING, flight: null, done: [] })
const MANY = withTools({ ...TOOLS_BUILDING, done: Array.from({ length: 6 }, (_, i) => ({ title: 'Done item ' + (i + 1), time: '1' + i + ':00', sha: 'abc000' + i })) })

test('their In flight card says what went live last, like the build lane\'s last release: idle or building', () => {
  expect(said(must(board(IDLE, 95, { tools: true }), 'tf-last'))).toBe("Last done The queues' pause line says when builds go on · 15:30")
  const card = must(board(BUILDING, 95, { tools: true }), 'tools-flight')
  expect(said(must(card, 'tf-title'))).toBe('Tools card and Tools in flight on the dev board')
  expect(said(must(card, 'tf-last'))).toMatch(/^Last done The queues' pause line/)
  const cut = withTools({ ...TOOLS_BUILDING, flight: null, done: [DONE[1]!] })
  expect(said(must(board(cut, 60, { tools: true }), 'tf-last'))).toMatch(/^Last done A runner that waits.*… · 14:48$/)   // the title cut, never the time
})

test('their Done, under their Queue: today\'s items newest first, each its time, its title and its commit', () => {
  for (const cols of [140, 95, 60]) {
    const b = board(BUILDING, cols, { tools: true })
    expect(blocks(must(b, 'devtools')).map((c) => [keyOf(c), c.props?.width]))
      .toEqual([['devtools-head', cols - 4], ['tools-flight', cols - 4], ['tools', cols - 4], ['done', cols - 4]])
  }
  const card = must(board(BUILDING, 140, { tools: true }), 'done')
  expect([said(must(card, 'done-h')), said(must(card, 'done-about'))]).toEqual(['▾ DONE', '3 today'])
  expect(said(must(card, 'dn0'))).toMatch(/^15:30  The queues' pause line says when builds go on +fabd493$/)
  expect([1, 2].map((k) => said(must(card, 'dn' + k)).slice(0, 7))).toEqual(['14:48  ', '13:57  '])
  expect(said(must(board(BUILDING, 95, { tools: true }), 'dn1'))).toMatch(/…  +5f87349$/)      // a long title cut, the commit kept
  expect(said(must(board(BUILDING, 140), 'devtools-h'))).toMatch(/6 waiting · 3 done today$/)   // folded: the title line counts them
})

test('nothing done today: no Last done line, no count, and a Done that says so', () => {
  const b = board(NONE, 95, { tools: true })
  expect(find(b, 'tf-last')).toBeUndefined()
  expect(texts(must(b, 'done')).join('|')).toBe('▾ |DONE|Nothing done today.')
  expect(said(must(board(NONE, 95), 'devtools-h'))).not.toMatch(/done today/)
  const unread = withTools({ ...TOOLS_BUILDING, flight: null })                            // an older read, no `done`
  expect(texts(must(board(unread, 95, { tools: true }), 'done')).join('|')).toBe('▾ |DONE|Nothing done today.')
})

test('more than 4: they scroll with their ▲ ▼, and with the keys once a click selects them', async ($, on) => {
  const head = must(board(MANY, 140, { tools: true }), 'done-about')
  expect(said(head)).toMatch(/^6 today · 1–4 of 6/)
  stubs(on, [MANY])
  const ui = await opened($, 140)
  await clickTitle(ui, 'devtools-title')
  await has(ui, 'Done item 4')
  expect(await ui.find({ type: 'Text', text: 'Done item 5' })).toBeUndefined()
  await ui.press({ key: 'dn-down' })
  await has(ui, 'Done item 5')
  await click(ui, 'done')
  expect(await edge(ui, 'done')).toBe('#93a5ff')
  await ui.key({ key: 'down', in: 'hit-done' })
  await has(ui, 'Done item 6')
})
