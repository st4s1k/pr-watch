// Every lane's Done under its Queue (the maintainer, 2026-10-24: "done (forever until mark all as seen)"): Features,
// Bugs and Tests as the Tools have it, each item's day and time, title and commit, newest first; Mark all seen on its
// title line, folded too; an empty Done not drawn; "N done" on every heading, 0 too.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, ToolsDone } from '../hooks/model.ts'
import { SHIPPING } from './fixtures.ts'
import { blocks, board, has, keyOf, must, opened, said, stubs, titleLine, TOOLS } from './kit.tsx'

const item = (title: string, day: string, sha: string): ToolsDone => ({ title, time: day.slice(6), day, sha })
const FEATURES = [item('The queues\' pause line says when builds go on', '10-24 15:30', 'fabd493'),
  item('Released lists the newest release first', '10-23 22:41', 'a09c3be')]
const DONE: BoardData = { ...SHIPPING, done: { queue: FEATURES, bugs: [item('A bug fixed', '10-24 11:02', '5f87349')],
  testfix: [item('A failing test passes', '10-24 13:57', 'fe251d2')] }, done_seen: { queue: '11:42', bugs: '', testfix: '' },
  done_release: '6c7800449f933b06b4f4136ae92fec10c86ea85e' }

test('each lane holds its Done under its Queue; an empty one is not drawn', () => {
  for (const cols of [140, 95, 60]) {
    const b = board(DONE, cols)
    expect(blocks(must(b, 'group-features')).map(keyOf).slice(-2)).toEqual(['queue', 'queueDone'])
    expect(blocks(must(b, 'group-bugs')).map(keyOf).slice(-2)).toEqual(['bugs', 'bugsDone'])
    expect(blocks(must(b, 'group-tests')).map(keyOf).slice(-2)).toEqual(['testfix', 'testfixDone'])
  }
  const empty = board({ ...DONE, done: { queue: [] } }, 95)
  expect(blocks(must(empty, 'group-features')).map(keyOf).at(-1)).toBe('queue')
})

test('its rows: day and time, title, commit at the right end, newest first', () => {
  const card = must(board(DONE, 140), 'queueDone')
  expect(said(must(card, 'qd0'))).toMatch(/^10-24 15:30  The queues' pause line says when builds go on +fabd493$/)
  expect(said(must(card, 'qd1'))).toMatch(/^10-23 22:41  Released lists/)
})

test('its title line has Mark all seen, open and folded; it says how many since the last press, or today', () => {
  expect(titleLine(must(board(DONE, 140), 'queueDone-head'))).toMatch(/^▾ DONE +4 ▾  \[ Mark all seen \]$/)
  expect(said(must(board(DONE, 140), 'queueDone-about'))).toBe('2 since you last marked')
  expect(titleLine(must(board(DONE, 140, { folded: ['queueDone'] }), 'queueDone-head')))
    .toMatch(/^▸ DONE  2 since you last marked +4 ▾  \[ Mark all seen \]$/)
  expect(said(must(board(DONE, 140), 'bugsDone-about'))).toBe('1 today')                    // never pressed
})

test('every heading says how many are done, 0 too', () => {
  const b = board(DONE, 140)
  expect(said(must(b, 'group-features-h'))).toMatch(/^▾ FEATURES  ● building · 3 waiting · 2 done · 0 parked$/)
  expect(said(must(b, 'group-bugs-h'))).toMatch(/ · 1 done · 0 parked$/)
  expect(said(must(b, 'group-tests-h'))).toMatch(/ · 1 done · 0 parked$/)
  expect(said(must(board(SHIPPING, 140), 'group-features-h'))).toMatch(/ · 0 done · 0 parked$/)
})

test('Mark all seen on Features: the time pressed and the newest release kept in its own file; its Done goes at once', async ($, on) => {
  const { calls } = stubs(on, [DONE])
  const ui = await opened($, 140)
  await has(ui, 'Released lists the newest release first')
  await ui.press({ key: 'queueDone-seen' })
  const [path, when] = calls.writes.find(([p]) => p.endsWith('/state/.done-seen-queue')) || []
  expect([path, when]).toEqual([TOOLS + '/state/.done-seen-queue', expect.stringMatching(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d 6c7800449f933b06b4f4136ae92fec10c86ea85e\n$/)])
  expect(await ui.find({ type: 'Text', text: 'Released lists the newest release first' })).toBeUndefined()
  await has(ui, 'A bug fixed')                                                               // the other lanes keep theirs
})
