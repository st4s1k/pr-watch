// Every list on the board is drawn by one list card (ui/List.tsx): Queue, Bugs, the tools' Queue, Released and the
// every lane's Done have the same title line (the title and its words, the rows dropdown, ▲ ▼ only when the list holds more
// than it shows) and the same blue border once selected; Released and Done keep their pick as the queues do.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, QueueItem } from '../hooks/model.ts'
import { drawnRows } from '../hooks/fit.ts'
import { place, type Node } from '../hooks/layout.ts'
import { CHOICES, FILL, FIRST_PICKS, type ListKey } from '../hooks/lists.ts'
import { BUGS_BUILDING, FILLED, LONG, PARKED, releases, TOOLS_BUILDING } from './fixtures.ts'
import { board, clickTitle, drawBoard, drawn, face, find, has, must, opened, pick, said, start, stubs, titleLine } from './kit.tsx'

const ALL_LISTS: [ListKey, string][] = [['queue', 'QUEUE'], ['bugs', 'QUEUE'], ['tools', 'QUEUE'], ['released', 'RELEASED'], ['done', 'DONE'],
  ['queueDone', 'DONE'], ['bugsDone', 'DONE'], ['testfixDone', 'DONE'], ['queueParked', 'PARKED'], ['bugsParked', 'PARKED'],
  ['testfixParked', 'PARKED'], ['toolsParked', 'PARKED']]
const isDone = (list: ListKey) => /^done$|Done$/.test(list)
const bugs = Array.from({ length: 9 }, (_, i): QueueItem => ({ n: i + 1, title: 'Bug ' + (i + 1), size: 'S', kind: 'bug', building: false }))
const done = Array.from({ length: 6 }, (_, i) => ({ title: 'Done item ' + (i + 1), time: '1' + i + ':00', sha: 'abc000' + i }))
// Each list holds more than it shows at first
const MORE: BoardData = { ...LONG, bugs: { ...BUGS_BUILDING, queue: { ...BUGS_BUILDING.queue!, next: bugs, count: 9 } }, releases: releases(40),
  tools: { ...TOOLS_BUILDING, done }, done: { queue: done, bugs: done, testfix: done }, parked: PARKED }
const blue = '#93a5ff'

test('each list has the same title line: its words, the rows dropdown, ▲ ▼ only when it holds more than it shows', () => {
  for (const cols of [140, 95]) {
    const b = board(MORE, cols, { tools: true })
    for (const [list, title] of ALL_LISTS) {
      const line = titleLine(must(b, list + '-head'))
      expect(list + ': ' + line).toMatch(new RegExp('^' + list + ': ▾ ' + title + ' +\\d+ ▾  ' + (isDone(list) ? '\\[ Mark all seen \\] ' : '') + '\\[ ▲ \\] \\[ ▼ \\]$'))
      expect([list, line.length]).toEqual([list, Number(must(b, list).props?.width) - 4])
    }
    const whole = board(MORE, cols, { tools: true, picks: Object.fromEntries(ALL_LISTS.map(([l]) => [l, 'all'])) })
    for (const [list] of ALL_LISTS) expect(list + ': ' + titleLine(must(whole, list + '-head'))).toMatch(/: \S.* all ▾(  \[ Mark all seen \])?$/)
  }
  const few = board({ ...MORE, tools: { ...TOOLS_BUILDING, done: done.slice(0, 2) }, releases: releases(2) }, 95, { tools: true })
  expect(titleLine(must(few, 'released-head'))).toMatch(/^▾ RELEASED +3 ▾$/)   // all shown: no ▲ ▼
  expect(said(must(few, 'released-about'))).toBe('1 new since you last looked')
  expect(titleLine(must(few, 'done-head'))).toMatch(/^▾ DONE +4 ▾  \[ Mark all seen \]$/)   // its own button stays
  expect(said(must(few, 'done-about'))).toBe('2 today')
  expect([find(few, 'r-up'), find(few, 'dn-down')]).toEqual([undefined, undefined])
})

test('each list, once selected, has the same blue border, and only it', () => {
  for (const [list] of ALL_LISTS) {
    const b = board(MORE, 140, { tools: true, selected: list })
    expect(ALL_LISTS.map(([l]) => must(b, l).props?.borderColor)).toEqual(ALL_LISTS.map(([l]) => (l === list ? blue : undefined)))
  }
})

test('Released shows 3 until a pick: its dropdown says 3, no option ticked', () => {
  const b = board(FILLED, 140)
  expect(drawnRows(b).released).toBe(3)
  expect(face(must(b, 'rows-released'))).toBe('3 ▾')
  const open = drawBoard(FILLED, 140, { open: 'rows-released' }).list
  expect([open?.value, open?.options.map((o) => o.value)]).toEqual([FILL, CHOICES])
  expect(face(must(board(FILLED, 95), 'rows-released'))).toBe('3 ▾')                    // narrow too
  const ring: string[] = []                                                        // where a click on its face puts the ring
  const opens = (picks = {}) => (must(board(FILLED, 140, { picks, onOpen: (id, value) => ring.push(id + ':' + value) }), 'rows-released') as
    unknown as { onPress: () => void }).onPress()
  opens()
  opens({ released: '6' })
  expect(ring).toEqual(['rows-released:4', 'rows-released:6'])                    // before a pick its first option: ↑ ↓ and Enter work
  const four = board(FILLED, 140, { picks: { released: '4' } })
  expect([drawnRows(four).released, face(must(four, 'rows-released')), place(four, 140, 'released')!.height]).toEqual([4, '4 ▾', 4 + 2 * 4])
})

test('a pick on Released and on Done is kept, shows that many, and comes back after a reload', async ($, on) => {
  const kept: unknown[] = []
  on('state.set', ($, e, next) => {
    if (e.key === 'rows') kept.push(e.value)
    return next(e)
  })
  stubs(on, [MORE])
  const ui = await opened($, 140)
  await pick(ui, 'rows-released', '6')
  expect(await drawn(ui, 'released-about')).toMatch(/1–6 of 40/)
  await ui.press({ key: 'r-down' })                                                // a page: the 6 it shows
  expect(await drawn(ui, 'released-about')).toMatch(/7–12 of 40/)
  await clickTitle(ui, 'group-tools-title')
  expect(await ui.find({ type: 'Text', text: 'Done item 5' })).toBeUndefined()
  await pick(ui, 'rows-done', '6')
  await has(ui, 'Done item 6')
  expect(await drawn(ui, 'done-about')).toBe('6 today')                          // all shown: no where-it-is words
  expect(kept.at(-1)).toEqual({ ...FIRST_PICKS, released: '6', done: '6' })
  await start($)                                                                   // a reload reads back what was kept
  expect(await drawn(ui, 'released-about')).toMatch(/of 40/)
  const tree = (await ui.drawn()) as unknown as Node
  expect([face(must(tree, 'rows-released')), face(must(tree, 'rows-done'))]).toEqual(['6 ▾', '6 ▾'])
})
