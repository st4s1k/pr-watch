// The Jira card: its own read on its own timer (jira.ts), what is new, "mark read", and the card's rows (rows/jira.ts)
import { expect, test } from 'claude-code/testing'
import { allRows, board, innerWidth, rowWidth } from '../hooks/lines.ts'
import type { JiraTicket } from '../hooks/model.ts'
import { BOARD, cardOf, command, fits, has, hasNot, mount, said, start, stubs } from './kit.ts'

test('jira: its own read, what is new on the card and in the status line, seen kept for every session', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls, clock } = stubs(on, { store: saved })
  await start($)
  await clock.advance(3000)                                                 // the first Jira read, a moment after start
  const jiraRead = calls.runs.find((r) => r.includes('--jira'))
  expect(jiraRead).toBeDefined()
  expect(jiraRead?.includes('--json')).toBe(false)                         // apart from the board's own read
  expect(calls.status.at(-1)).toMatch(/ · 5 new on Jira$/)
  await command($)
  const ui = await mount($)
  await has(ui, /^JIRA · ABC-100/)
  await has(ui, 'NEW SINCE YOU LAST LOOKED')
  await has(ui, /^comment: QA passed on dev/)
  await has(ui, /^status: Closed → Open/)
  await has(ui, /^assigned to you/)
  await hasNot(ui, /Picking this up/)                                       // your own comment
  await has(ui, 'TICKETS')
  await has(ui, /^In QA/)
  await has(ui, /^1 closed/)
  expect(await ui.find({ key: 'jira-ABC-101' })).toBeDefined()               // the closed one, still a link
  expect((await ui.find({ key: 'jira-seen' }))?.props.label).toBe('mark read')
  await ui.press({ key: 'jira-seen' })
  expect(saved.get('jiraSeen')).toEqual(Object.fromEntries(BOARD.jira.tickets.map((t) => [t.key, t.updated])))
  const again = calls.runs.filter((r) => r.includes('--jira')).at(-1) || []
  expect(JSON.parse(again[again.indexOf('--jira-seen') + 1] || '{}')['ABC-102']).toBe('2026-10-06T09:05:00+0000')
})

test('the jira card: every row fits, the newest 8 changes show with how many earlier, closed subtasks fold', () => {
  const events = Array.from({ length: 11 }, (_, i) => ({ key: 'ABC-' + (100 + i), at: '11:' + String(10 + i), who: 'someone with a long name ' + i,
    kind: 'change', what: 'status: Ready to Test → Reopened '.repeat(3), url: 'https://jira.example/browse/ABC-1' }))
  const tickets: JiraTicket[] = [...BOARD.jira.tickets, ...Array.from({ length: 9 }, (_, i) => ({ key: 'ABC-30' + i, rel: 'linked', summary: '', status: 'Closed',
    assignee: 'dev.one', updated: '', closed: true, url: 'https://jira.example/browse/ABC-30' + i }))]
  for (const columns of [60, 80, 95, 110, 140]) {
    const rows = cardOf(board(BOARD, columns, [], '', { jira: { ok: true, why: '', new: 11, events, tickets } }), 'jira')
    for (const r of rows) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
    expect(rows.filter((r) => r.key.startsWith('jira-ev-')).length).toBe(8)
    expect(said(rows.find((r) => r.key === 'jira-earlier'))).toBe('  +3 earlier')
    expect(said(rows.find((r) => r.key === 'jira-closed'))).toMatch(/^ {2}├─ 1 closed +ABC-101$/)
    expect(rows.filter((r) => /^jira-t-ABC-30/.test(r.key)).length).toBe(9)      // a closed link shows, its word says why
  }
  const quiet = cardOf(board(BOARD, 95, [], '', { jira: { ...BOARD.jira, new: 0, events: [] } }), 'jira')
  expect(quiet.map((r) => r.key)).not.toContain('jira-new-h')
  expect(said(quiet[0])).toMatch(/nothing new$/)
})

test('the jira card says why when Jira cannot be read', () => {
  const rows = allRows(board(BOARD, 95, [], '', { jira: { ok: false, why: 'no Jira credentials', tickets: [], events: [], new: 0 } }))
  expect(said(rows.find((r) => r.key === 'jira-h'))).toMatch(/^JIRA +no Jira credentials$/)
})

test('the tickets as a tree: the story, its open subtasks with their links, the closed ones folded, then the story\'s links in Jira\'s words', () => {
  const t = (key: string, rel: string, status: string, more: Partial<JiraTicket> = {}): JiraTicket =>
    ({ key, rel, status, assignee: 'you', updated: '', closed: status === 'Closed', url: 'https://jira.example/browse/' + key, ...more })
  const tickets = [t('API-3339', 'story', 'Pending'), t('API-3894', 'subtask', 'Closed', { via: 'API-3339' }),
    t('API-3895', 'subtask', 'Pending', { via: 'API-3339' }), t('API-3896', 'subtask', 'Pending', { via: 'API-3339' }),
    t('API-3897', 'subtask', 'Closed', { via: 'API-3339' }),
    t('JS-18', 'linked', 'In Progress', { via: 'API-3339', how: 'implements', assignee: '' }),
    t('API-3326', 'linked', 'Closed', { via: 'API-3339', how: 'blocked by', assignee: 'someone' }),
    t('API-4000', 'linked', 'Open', { via: 'API-3896', how: 'relates to', assignee: 'someone' })]
  const rows = cardOf(board(BOARD, 95, [], '', { jira: { ok: true, new: 0, events: [], tickets } }), 'jira')
  const tree = rows.slice(rows.findIndex((r) => r.key === 'jira-t-h') + 1).map((r) => said(r).replace(/ {2,}/g, '  ').trimEnd())
  expect(tree).toEqual([
    '  API-3339  story  Pending  you',
    '  ├─ API-3895  Pending  you',
    '  ├─ API-3896  Pending  you',
    '  │  ╰─ relates to  API-4000  Open  someone',
    '  ├─ 2 closed  API-3894  API-3897',
    '  ├─ implements  JS-18  In Progress  nobody',
    '  ╰─ blocked by  API-3326  Closed  someone',
  ])
  fits({ ...BOARD, jira: { ok: true, new: 0, events: [], tickets } })
})
