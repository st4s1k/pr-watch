// A click on a card's heading line folds the card to that line, another opens it (fold.ts, scroll.ts); which cards are
// folded is kept for every session. The maintainer, 2026-10-09: "I want to be able to click the header of any card and
// collapse it"
import { expect, test } from 'claude-code/testing'
import { headClick } from '../hooks/fold.ts'
import { board, tops } from '../hooks/lines.ts'
import type { BoardData } from '../hooks/model.ts'
import { folds, type BoardNode, type CardNode } from '../hooks/rows/text.ts'
import { BOARD, clickHead, fits, opened, said, stubs } from './kit.ts'

const CARDS = ['story', 'next', 'planning', 'subtasks', 'stack', 'acceptance', 'jira', 'slack', 'sessions']
const FOLDED = { fold: Object.fromEntries(CARDS.map((k) => [k, false])) }
const DATA: BoardData = {
  ...BOARD,
  counts: { ...BOARD.counts!, planned: 1 },
  planning: { done: false, steps: [{ name: 'Brief', state: 'done', fact: 'brief.md' }, { name: 'Survey', state: 'now', fact: '' }, { name: 'WORK.md', state: 'todo', fact: '' }] },
  slack: [{ url: 'https://slack.example/archives/C1/p1', file: 'WORK.md', what: 'the schema thread' }],
}
const cards = (nodes: BoardNode[]) => nodes.filter((n): n is CardNode => n.k === 'card')

test('every card folds to its heading, a ▸ before its title, and the heading still says what the card holds', () => {
  const open = cards(board(DATA, 95, [], '', { fold: { jira: true, sessions: true } }))
  expect(open.map((n) => n.key)).toEqual(CARDS)
  expect(open.map((n) => [n.key, folds(n.rows[0])])).toEqual(CARDS.map((k) => [k, true]))
  const shut = cards(board(DATA, 95, [], '', FOLDED))
  expect(shut.map((n) => [n.key, n.rows.length, folds(n.rows[0])])).toEqual(CARDS.map((k) => [k, 1, false]))
  const head = (key: string) => said(shut.find((n) => n.key === key)!.rows[0])
  expect(head('story')).toMatch(/^▸ ABC-100 .* \d+% · \d+ of \d+ steps +\S+ +Pause$/)
  expect(head('next')).toMatch(/^▸ Next +Wait for CI on PR #152/)
  expect(head('planning')).toMatch(/^▸ Planning +1 of 3 done$/)
  expect(head('subtasks')).toMatch(/^ ▸ Subtasks +1 running · 1 waiting · 1 approved$/)
  expect(head('stack')).toMatch(/^▸ Branches +4 open PRs$/)
  expect(head('acceptance')).toMatch(/^▸ Acceptance +5 drafted · 1 waiting$/)
  expect(head('slack')).toMatch(/^▸ Slack +1 thread link$/)
  fits(DATA, ['ABC-101'], FOLDED)
  const stories = cards(board(DATA, 95, [], '', { view: 'stories', fold: { stories: false } }))
  expect(stories.map((n) => [n.key, n.rows.length])).toEqual([['stories', 1]])
  expect(said(stories[0]!.rows[0])).toMatch(/^▸ Stories +\d+ stor(y|ies)/)
})

test('a click on the heading line, or the border over it, folds or opens the card; lower down, or where nothing folds, it does not', () => {
  const nodes = board(BOARD, 95)
  expect(headClick(nodes, 'hit-subtasks', 1, 0)).toEqual({ key: 'subtasks', open: false })
  expect(headClick(nodes, 'hit-subtasks', 0, 0)).toEqual({ key: 'subtasks', open: false })   // its top border
  expect(headClick(nodes, 'hit-subtasks', 2, 0)).toBeNull()                                  // a subtask's row
  expect(headClick(nodes, 'hit-sessions', 1, 0)).toEqual({ key: 'sessions', open: true })     // one line: it opens
  expect(headClick(nodes, 'hit-buttons', 0, 0)).toBeNull()                                    // the buttons under the cards
  const unread = board({ ...BOARD, jira: { ...BOARD.jira, ok: false, why: 'no Jira token' } }, 95)
  expect(headClick(unread, 'hit-jira', 1, 0)).toBeNull()                                      // one line with nothing to open
  // Scrolled: the layer starts under the rows scrolled away, so its row 0 is the first row that shows
  const top = tops(nodes)[nodes.findIndex((n) => n.key === 'subtasks')]!
  expect(headClick(nodes, 'hit-subtasks', 0, top + 1)).toEqual({ key: 'subtasks', open: false })   // the border away
  expect(headClick(nodes, 'hit-subtasks', 0, top + 2)).toBeNull()                                  // the heading away too
})

test('a click on a heading folds the card and keeps it for every session; a click lower down does not', async ($, on) => {
  const saved = new Map<string, unknown>()
  stubs(on, { store: saved })
  const ui = await opened($)
  const head = async () => (await ui.find({ key: 'title' }))?.text || ''
  expect(await head()).toMatch(/^▾ ABC-100 /)
  expect(await ui.find({ key: 'meta' })).toBeDefined()
  await clickHead(ui, 'story')
  expect(await head()).toMatch(/^▸ ABC-100 .* \d+% · \d+ of \d+ steps/)
  expect(await ui.find({ key: 'meta' })).toBeUndefined()
  expect(saved.get('fold')).toEqual({ story: false })
  await ui.pointer({ type: 'down', x: 4, y: 3, button: 'left', in: 'hit-subtasks' })         // a subtask's row
  expect(saved.get('fold')).toEqual({ story: false })
  expect(await ui.find({ key: 'sub-ABC-101' })).toBeDefined()
  await clickHead(ui, 'story')
  expect(await ui.find({ key: 'meta' })).toBeDefined()
  expect(saved.get('fold')).toEqual({ story: true })
})

test('the folds kept are read back when a session starts', async ($, on) => {
  stubs(on, { store: new Map<string, unknown>([['fold', { subtasks: false, sessions: true }]]) })
  const ui = await opened($)
  expect((await ui.find({ key: 'sub-h' }))?.text).toMatch(/^ ▸ Subtasks /)
  expect(await ui.find({ key: 'sub-ABC-101' })).toBeUndefined()
  expect((await ui.find({ key: 'sess-h' }))?.text).toMatch(/^▾ Sessions /)                   // opened, with no conversation
  expect(await ui.find({ key: 'meta' })).toBeDefined()                                         // the others as they were
})
