// The Jira card: its own read on its own timer (jira.ts), what is new, "mark read", and the card's rows (rows/jira.ts)
import { expect, test } from 'claude-code/testing'
import { allRows, board, innerWidth, rowWidth } from '../hooks/lines.ts'
import type { JiraTicket } from '../hooks/model.ts'
import { statusTone } from '../hooks/rows/jira.ts'
import { BOARD, cardOf, clickHead, command, FIXTURE, fits, has, hasNot, mount, picked, said, settle, start, stubs, told } from './kit.ts'

test('jira: its own read, what is new on the card and in the status line, seen kept for every session', async ($, on) => {
  const saved = picked()
  const { calls, clock } = stubs(on, { store: saved })
  await start($)
  await clock.advance(3000)                                                 // the first Jira read, a moment after start
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  expect(calls.status.at(-1)).toMatch(/ · 5 new on Jira$/)                 // apart from the board's own read
  await command($)
  const ui = await mount($)
  const head = async () => (await ui.find({ key: 'jira-h' }))?.text || ''
  expect(await head()).toMatch(/^▾ Jira · ABC-100 /)                            // news: open by itself
  await has(ui, 'New since you last looked')
  await has(ui, /^comment: QA passed on dev/)
  await has(ui, /^status: Closed → Open/)
  await has(ui, /^assigned to you/)
  await hasNot(ui, /Picking this up/)                                       // your own comment
  await has(ui, 'Tickets')
  await has(ui, /^In QA/)
  await has(ui, /^Done/)                                                    // the closed subtask, a row like the open ones
  await hasNot(ui, /^\d+ closed/)                                           // no closed link: no fold line
  expect(await ui.find({ key: 'jira-ABC-101' })).toBeDefined()               // still a link
  expect((await ui.find({ key: 'jira-seen' }))?.props.label).toBe('Mark read')
  await clickHead(ui, 'jira')                                               // folded by hand, news and all
  expect(await head()).toMatch(/^▸ Jira · ABC-100 /)
  await hasNot(ui, 'New since you last looked')
  expect((await ui.find({ key: 'jira-seen' }))?.props.label).toBe('Mark read')   // the heading still says it
  await clickHead(ui, 'jira')
  await has(ui, 'New since you last looked')
  await ui.press({ key: 'jira-seen' })
  expect(saved.get('jiraSeen')).toEqual(Object.fromEntries(BOARD.jira.tickets.map((t) => [t.key, t.updated])))
  await has(ui, 'nothing new')                                              // read again with what was seen
})

test('the jira card: every row fits, the newest 8 changes show with how many earlier, every closed link folds', () => {
  const events = Array.from({ length: 11 }, (_, i) => ({ key: 'ABC-' + (100 + i), at: '11:' + String(10 + i), who: 'someone with a long name ' + i,
    kind: 'change', what: 'status: Ready to Test → Reopened '.repeat(3), url: 'https://jira.example/browse/ABC-1' }))
  const tickets: JiraTicket[] = [...BOARD.jira.tickets, ...Array.from({ length: 9 }, (_, i) => ({ key: 'ABC-30' + i, rel: 'linked', summary: '', status: 'Closed',
    assignee: 'dev.one', updated: '', closed: true, url: 'https://jira.example/browse/ABC-30' + i }))]
  for (const columns of [60, 80, 95, 110, 140]) {
    const rows = cardOf(board(BOARD, columns, [], '', { jira: { ok: true, why: '', new: 11, events, tickets } }), 'jira')
    for (const r of rows) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
    expect(rows.filter((r) => r.key.startsWith('jira-ev-')).length).toBe(8)
    expect(said(rows.find((r) => r.key === 'jira-earlier'))).toBe('  +3 earlier')
    expect(said(rows.find((r) => r.key === 'jira-closed'))).toMatch(/^ {2}╰─ 9 closed +ABC-300 /)   // the closed links only
    expect(rows.filter((r) => /^jira-t-ABC-30/.test(r.key)).length).toBe(0)
  }
  const quiet = cardOf(board(BOARD, 95, [], '', { jira: { ...BOARD.jira, new: 0, events: [] } }), 'jira')
  expect(quiet.length).toBe(1)                                              // nothing new: one line, until opened
  expect(said(quiet[0])).toMatch(/^▸ Jira · ABC-100 +nothing new · 3 open$/)
  fits(BOARD, [], { jira: { ...BOARD.jira, new: 0, events: [] } })
  fits(BOARD, [], { jira: { ...BOARD.jira, new: 0, events: [] }, fold: { jira: true } })
})

test('the jira card says why when Jira cannot be read', () => {
  const rows = allRows(board(BOARD, 95, [], '', { jira: { ok: false, why: 'No Jira credentials.', tickets: [], events: [], new: 0 } }))
  expect(said(rows.find((r) => r.key === 'jira-h'))).toMatch(/^Jira +No Jira credentials\.$/)
})

test('the tickets as a tree: the story, its subtasks in order, closed ones too, with their links, the closed links folded, then the story\'s links in Jira\'s words', () => {
  const t = (key: string, rel: string, status: string, more: Partial<JiraTicket> = {}): JiraTicket =>
    ({ key, rel, status, assignee: 'you', updated: '', closed: status === 'Closed', url: 'https://jira.example/browse/' + key, ...more })
  const tickets = [t('ABC-3339', 'story', 'Pending'), t('ABC-3894', 'subtask', 'Closed', { via: 'ABC-3339' }),
    t('ABC-3895', 'subtask', 'Pending', { via: 'ABC-3339' }), t('ABC-3896', 'subtask', 'Pending', { via: 'ABC-3339' }),
    t('ABC-3897', 'subtask', 'Closed', { via: 'ABC-3339' }),
    t('XY-18', 'linked', 'In Progress', { via: 'ABC-3339', how: 'implements', assignee: '' }),
    t('ABC-3326', 'linked', 'Closed', { via: 'ABC-3339', how: 'blocked by', assignee: 'someone' }),
    t('ABC-4000', 'linked', 'Open', { via: 'ABC-3896', how: 'relates to', assignee: 'someone' }),
    t('ABC-4001', 'linked', 'Open', { via: 'ABC-3894', how: 'relates to', assignee: 'someone' })]
  const rows = cardOf(board(BOARD, 95, [], '', { jira: { ok: true, new: 0, events: [], tickets }, fold: { jira: true } }), 'jira')
  const tree = rows.slice(1).map((r) => said(r).replace(/ {2,}/g, '  ').trimEnd())
  expect(tree).toEqual([
    '  ABC-3339  story  Pending  you',
    '  ├─ ABC-3894  Closed  you',
    '  │  ╰─ relates to  ABC-4001  Open  someone',
    '  ├─ ABC-3895  Pending  you',
    '  ├─ ABC-3896  Pending  you',
    '  │  ╰─ relates to  ABC-4000  Open  someone',
    '  ├─ ABC-3897  Closed  you',
    '  ├─ implements  XY-18  In Progress  nobody',
    '  ╰─ 1 closed  ABC-3326',
  ])
  fits({ ...BOARD, jira: { ok: true, new: 0, events: [], tickets } })
})

test('a closed subtask is a row in subtask order, its status dim; only closed links fold, and with none there is no fold line', () => {
  const t = (key: string, rel: string, status: string, more: Partial<JiraTicket> = {}): JiraTicket =>
    ({ key, rel, status, summary: 'Title ' + key, assignee: 'd.one', updated: '', closed: status === 'Closed', url: 'https://jira.example/browse/' + key, via: 'ABC-1', ...more })
  const story = t('ABC-1', 'story', 'Pending')
  const subs = [t('ABC-2', 'subtask', 'Pending'), t('ABC-3', 'subtask', 'Closed'), t('ABC-4', 'subtask', 'Pending')]
  const rows = (tickets: JiraTicket[]) => cardOf(board(BOARD, 95, [], '', { jira: { ok: true, new: 0, events: [], tickets }, fold: { jira: true } }), 'jira').slice(1)
  const plain = rows([story, ...subs])
  expect(plain.map((r) => r.key)).toEqual(['jira-t-ABC-1', 'jira-t-ABC-2', 'jira-t-ABC-3', 'jira-t-ABC-4'])
  expect(plain.map((r) => said(r).replace(/ {2,}/g, '  ').trimEnd().replace(/^ +/, ''))).toEqual([
    'ABC-1  story  Pending  d.one', '├─ ABC-2  Title ABC-2  Pending  d.one', '├─ ABC-3  Title ABC-3  Closed  d.one', '╰─ ABC-4  Title ABC-4  Pending  d.one'])
  const status = plain[2]!.segs.find((s) => 't' in s && s.t.startsWith('Closed'))
  expect(status).toMatchObject({ d: true })                                // the closed tone, the rest like an open row
  expect(plain[2]!.segs.some((s) => 'btn' in s && s.btn.key === 'jira-ABC-3')).toBe(true)
  const withLink = rows([story, ...subs, t('ABC-9', 'linked', 'Closed', { how: 'relates to' })])
  expect(withLink.map((r) => r.key).slice(-2)).toEqual(['jira-t-ABC-4', 'jira-closed'])
  expect(said(withLink.at(-1))).toMatch(/^ {2}╰─ 1 closed +ABC-9$/)         // a closed link still folds
})

test('the open links: blockers first, each word once over its group, a title after each key; shut, the open and blocked counts', () => {
  const t = (key: string, rel: string, status: string, summary: string, more: Partial<JiraTicket> = {}): JiraTicket =>
    ({ key, rel, status, summary, assignee: 'd.one', updated: '', closed: status === 'Closed', url: 'https://jira.example/browse/' + key, via: 'ABC-100', ...more })
  const tickets = [t('ABC-100', 'story', 'Pending', 'The story', { assignee: 'you' }), t('ABC-102', 'subtask', 'Pending', 'Publish revision', { assignee: 'you' }),
    t('ABC-300', 'linked', 'Blocked', 'Late fee rules', { via: 'ABC-102', how: 'relates to' }), t('ABC-101', 'subtask', 'Closed', 'Done'),
    t('XY-17', 'linked', 'In Progress', 'Revision in every event', { how: 'implements', assignee: '' }),
    t('ABC-298', 'linked', 'Closed', 'Old blocker', { how: 'blocked by' }), t('ABC-332', 'linked', 'Testing', 'Platform schema', { how: 'blocked by' }),
    t('ABC-334', 'linked', 'To Do', 'Platform release', { how: 'blocked by' }), t('ABC-331', 'linked', 'Closed', 'Column', { how: 'After' })]
  const jira = { ok: true, new: 0, events: [], tickets }
  const rows = cardOf(board(BOARD, 140, [], '', { jira, fold: { jira: true } }), 'jira')
  expect(rows.slice(1).map((r) => said(r).replace(/ {2,}/g, '  ').trimEnd())).toEqual([
    '  ABC-100  story  Pending  you',
    '  ├─ ABC-102  Publish revision  Pending  you',
    '  │  ╰─ relates to  ABC-300  Late fee rules  Blocked  d.one',
    '  ├─ ABC-101  Done  Closed  d.one',
    '  ├─ blocked by  ABC-332  Platform schema  Testing  d.one',
    '  ├─  ABC-334  Platform release  To Do  d.one',
    '  ├─ implements  XY-17  Revision in every event  In Progress  nobody',
    '  ╰─ 2 closed  ABC-298  ABC-331',
  ])
  const shut = cardOf(board(BOARD, 95, [], '', { jira }), 'jira')
  expect(shut.length).toBe(1)
  expect(said(shut[0])).toMatch(/^▸ Jira · ABC-100 +nothing new · 5 open · 1 blocked$/)
  expect(shut[0]!.segs.find((s) => 't' in s && s.t === '1 blocked')).toEqual({ t: '1 blocked', c: 'red' })
  for (const columns of [60, 80, 95, 110, 140]) {
    for (const r of cardOf(board(BOARD, columns, [], '', { jira, fold: { jira: true } }), 'jira')) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
  }
})

test('a ticket\'s status in the board\'s colours: red blocked, blue doing, amber waiting, dim closed, to do plain', () => {
  const tone = (status: string, closed = false) => statusTone({ key: 'ABC-1', rel: 'linked', status, assignee: '', updated: '', closed, url: '' })
  expect([tone('Done', true), tone('Blocked'), tone('In Progress'), tone('In Review'), tone('Testing'), tone('In QA'), tone('Pending'),
    tone('On Hold'), tone('Open'), tone('To Do')]).toEqual(['dim', 'red', 'blue', 'blue', 'blue', 'blue', 'amber', 'amber', null, null])
})

test('a linked ticket\'s PRs in any repo hang under it with where each stands; one that only mentions the key is not its', { timeoutMs: 40000 }, async ($, on) => {
  const { calls, clock, world } = stubs(on, { store: picked() })
  await start($)
  await clock.advance(3000)
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  await command($)
  const ui = await mount($, 110)                                            // news: the card is open
  expect(await ui.find({ key: 'jira-pr-acme-ledger-41' })).toBeDefined()
  expect(await ui.find({ key: 'jira-pr-acme-ledger-44' })).toBeDefined()     // its branch names the key
  expect(await ui.find({ key: 'jira-pr-acme-invoices-150' })).toBeUndefined()  // found by the search, its body only
  await has(ui, /^deployed/)
  world.fake = FIXTURE.with({ key_prs: null })                              // GitHub does not answer: the tickets still show
  await clock.advance(8 * 60 * 1000)
  await settle(clock, () => false, 500)
  expect(await ui.find({ key: 'jira-t-ABC-200' })).toBeDefined()
})
