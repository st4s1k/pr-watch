// What the tools runner delivered, under the Tools heading: "Last done <title> · 15:30" on their In flight card, their
// Done under their Queue (every item gone live since you last pressed its Mark all seen, newest first, each its time
// and commit), "3 done" in the heading. Nothing new: "0 done", and no Done card.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Tools } from '../hooks/model.ts'
import { SHIPPING, TOOLS_BUILDING, TOOLS_DONE as DONE } from './fixtures.ts'
import { blocks, board, click, clickTitle, edge, find, has, keyOf, must, opened, said, stubs, titleLine, TOOLS } from './kit.tsx'

const withTools = (t: Tools): BoardData => ({ ...SHIPPING, tools: t })
const IDLE = withTools({ ...TOOLS_BUILDING, flight: null, done: DONE })
const BUILDING = withTools({ ...TOOLS_BUILDING, done: DONE })
const NONE = withTools({ ...TOOLS_BUILDING, flight: null, done: [] })
const SEEN = withTools({ ...TOOLS_BUILDING, done: [], last: DONE[0]!, seen: '11:42' })   // pressed at 11:42, nothing since
const MANY = withTools({ ...TOOLS_BUILDING, done: Array.from({ length: 6 }, (_, i) => ({ title: 'Done item ' + (i + 1), time: '1' + i + ':00', sha: 'abc000' + i })) })

test('their In flight card says what went live last, like the build lane\'s last release: idle or building', () => {
  expect(said(must(board(IDLE, 95, { tools: true }), 'tf-last'))).toBe("Last done The queues' pause line says when builds go on · 15:30")
  const card = must(board(BUILDING, 95, { tools: true }), 'tools-flight')
  expect(said(must(card, 'tf-title'))).toBe('Tools card and Tools in flight on the dev board')
  expect(said(must(card, 'tf-last'))).toMatch(/^Last done The queues' pause line/)
  const cut = withTools({ ...TOOLS_BUILDING, flight: null, done: [DONE[1]!] })
  expect(said(must(board(cut, 60, { tools: true }), 'tf-last'))).toMatch(/^Last done A runner that waits.*… · 14:48$/)   // the title cut, never the time
})

test('their Done, under their Queue: the new items newest first, each its time, its title and its commit', () => {
  for (const cols of [140, 95, 60]) {
    const b = board(BUILDING, cols, { tools: true })
    expect(blocks(must(b, 'group-tools')).map((c) => [keyOf(c), c.props?.width]))
      .toEqual([['group-tools-head', cols], ['group-tools-rule', undefined], ['tools-flight', cols], ['tools', cols], ['done', cols]])
  }
  const card = must(board(BUILDING, 140, { tools: true }), 'done')
  expect([said(must(card, 'done-h')).trim(), find(card, 'done-about')]).toEqual(['▾ DONE  3 today', undefined])   // once, on the title line
  expect(said(must(card, 'dn0'))).toMatch(/^15:30  The queues' pause line says when builds go on +fabd493$/)
  expect([1, 2].map((k) => said(must(card, 'dn' + k)).slice(0, 7))).toEqual(['14:48  ', '13:57  '])
  expect(said(must(board(BUILDING, 95, { tools: true }), 'dn1'))).toMatch(/…  +5f87349$/)      // a long title cut, the commit kept
  expect(said(must(board(BUILDING, 140), 'group-tools-h'))).toMatch(/6 waiting · 3 done · 0 parked$/)       // folded: the heading counts them
})

test('its title line has Mark all seen, open and folded; folded it says how many are new', () => {
  expect(titleLine(must(board(BUILDING, 140, { tools: true }), 'done-head'))).toMatch(/^▾ DONE  3 today +4 ▾  \[ Mark all seen \]$/)
  const folded = titleLine(must(board(BUILDING, 140, { tools: true, folded: ['done'] }), 'done-head'))
  expect(folded).toMatch(/^▸ DONE  3 today +4 ▾  \[ Mark all seen \]$/)
  const since = withTools({ ...TOOLS_BUILDING, done: DONE, seen: '11:42' })
  expect(said(must(board(since, 140, { tools: true }), 'done-h')).trim()).toBe('▾ DONE  3 since you last marked')
})

test('a row says its day and time when the read gives it, else its time', () => {
  const old = withTools({ ...TOOLS_BUILDING, done: [{ ...DONE[0]!, time: 'yesterday 23:50', day: '10-23 23:50' }, DONE[1]!] })
  const b = board(old, 140, { tools: true })
  expect([said(must(b, 'dn0')), said(must(b, 'dn1'))]).toEqual([expect.stringMatching(/^10-23 23:50  The queues' pause line/),
    expect.stringMatching(/^14:48  A runner that waits/)])
})

test('nothing new since the last press: no Done card, "0 done" on the heading, and Last done stays', () => {
  const b = board(SEEN, 95, { tools: true })
  expect(find(b, 'done')).toBeUndefined()
  expect(said(must(b, 'tf-last'))).toMatch(/^Last done The queues' pause line/)
  expect(said(must(board(SEEN, 95), 'group-tools-h'))).toMatch(/ · 0 done/)
})

test('never pressed and nothing done today: no Last done line, "0 done", and no Done card', () => {
  const b = board(NONE, 95, { tools: true })
  expect([find(b, 'tf-last'), find(b, 'done')]).toEqual([undefined, undefined])
  expect(said(must(board(NONE, 95), 'group-tools-h'))).toMatch(/ · 0 done/)
  const unread = withTools({ ...TOOLS_BUILDING, flight: null })                            // an older read, no `done`
  expect(find(board(unread, 95, { tools: true }), 'done')).toBeUndefined()
})

test('Mark all seen: kept as the time pressed, the Done card goes at once, Last done stays', async ($, on) => {
  const { calls } = stubs(on, [BUILDING])
  const ui = await opened($, 140)
  await clickTitle(ui, 'group-tools-title')
  await has(ui, "The queues' pause line says when builds go on")
  await ui.press({ key: 'dn-seen' })
  const [path, when] = calls.writes.find(([p]) => p.endsWith('/state/.tools-done-seen')) || []
  expect([path, when]).toEqual([TOOLS + '/state/.tools-done-seen', expect.stringMatching(/^\d{4}-\d\d-\d\dT(\d\d:\d\d):\d\d\n$/)])
  await has(ui, /^Last done /)
  expect(await ui.find({ type: 'Text', text: 'The In flight bar is one unbroken bar' })).toBeUndefined()
})

test('more than 4: they scroll with their ▲ ▼, and with the keys once a click selects them', async ($, on) => {
  const head = must(board(MANY, 140, { tools: true }), 'done-about')
  expect(said(head)).toBe('1–4 of 6')
  stubs(on, [MANY])
  const ui = await opened($, 140)
  await clickTitle(ui, 'group-tools-title')
  await has(ui, 'Done item 4')
  expect(await ui.find({ type: 'Text', text: 'Done item 5' })).toBeUndefined()
  await ui.press({ key: 'dn-down' })
  await has(ui, 'Done item 5')
  await click(ui, 'done')
  expect(await edge(ui, 'done')).toBe('#93a5ff')
  await ui.key({ key: 'down', in: 'hit-done' })
  await has(ui, 'Done item 6')
})
