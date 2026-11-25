// The board laid out as cards of rows (lines.ts, rows/): pure, no stubs
import { expect, test } from 'claude-code/testing'
import { allRows, board, innerWidth, rowWidth } from '../hooks/lines.ts'
import type { BoardData } from '../hooks/model.ts'
import type { Row } from '../hooks/rows/text.ts'
import { BOARD, cardOf, fits, said } from './kit.ts'

const find = (rows: Row[], key: string) => rows.find((r) => r.key === key)

test('every line fits its card at every width, collapsed and opened, the foldable cards open and shut', () => {
  fits(BOARD, ['ABC-101', 'ABC-102', 'ABC-103'])
  fits(BOARD, ['ABC-101', 'ABC-102', 'ABC-103'], { fold: { jira: true, sessions: true } })
  fits(BOARD, ['ABC-101', 'ABC-102', 'ABC-103'], { fold: { jira: false, sessions: false } })
})

test('the board is cards: story, then next, what to do, read first; subtasks, branches, acceptance, Jira, sessions; the buttons', () => {
  expect(board(BOARD, 95, []).map((n) => n.k + ':' + n.key)).toEqual(
    ['card:story', 'card:next', 'card:subtasks', 'card:stack', 'card:acceptance', 'card:jira', 'card:sessions', 'row:buttons'])
})

test('two active subtasks carry the edge, the others none', () => {
  const edges = allRows(board(BOARD, 95, [])).filter((r) => r.key.startsWith('sub-ABC')).map((r) => [r.key, said({ ...r, segs: r.segs.slice(0, 1) })])
  expect(edges).toEqual([['sub-ABC-101', '▎'], ['sub-ABC-102', '▎'], ['sub-ABC-103', ' ']])
})

test('the branches card: a tree per repo from its default branch, every repo named when there are several, other stories dim', () => {
  const rows = cardOf(board(BOARD, 95, []), 'stack')
  const lines = rows.map((r) => said(r).replace(/ {2,}.*$/, '').trimEnd())
  expect(lines[0]).toBe('▾ Branches')
  expect(lines).toContain('⎇ acme-platform · main')                         // another repo: named
  expect(lines).toContain('⎇ acme-invoices · main')                         // this repo too, as there are two
  expect(rows.find((r) => r.key === 'stack-acme-invoices · main')?.segs.at(-1)).toEqual({ t: 'main', b: true, c: 'blue' })   // the default branch in blue
  const other = rows.find((r) => r.key === 'stack-acme-platform · main')
  expect(other?.segs.slice(1)).toEqual([{ t: 'acme-platform', b: true }, { t: ' · ', d: true }, { t: 'main', b: true, c: 'blue' }])
  const mine = rows.findIndex((r) => r.key === 'stack-acme-invoices · main')
  expect(rows[mine - 1]?.segs).toEqual([])                                  // a blank line parts one repo's tree from the next
  expect(rows.filter((r) => !r.segs.length).length).toBe(1)                 // and only there
  const full = rows.map(said)
  const at = lines.indexOf('⎇ acme-invoices · main')
  expect(full[at + 1]).toMatch(/^╰─ #149 {2}ABC-98 +other story$/)
  expect(full[at + 2]).toMatch(/^ {3}╰─ #150 {2}ABC-99 +other story$/)
  expect(full[at + 3]).toMatch(/^ {6}╰─ #152 {2}ABC-102 {2}Display language.* +● CI running$/)
})

test('with one repo the branches card names only the default branch', () => {
  const one = { ...BOARD, stack: BOARD.stack.filter((c) => c.repo === 'acme-invoices') }
  const rows = cardOf(board(one, 95, []), 'stack')
  expect(said(rows[1])).toBe('⎇ main')
  expect(rows.filter((r) => !r.segs.length).length).toBe(0)                 // one tree: no blank line
})

test('PR numbers carry a dot in their colour; Needs you lists the PRs to act on, Approved the approved ones', () => {
  const sub = BOARD.subtasks.find((x) => x.key === 'ABC-102')!
  const pr = { ...sub.prs[0]!, status: '2 comments', tone: 'red' as const, comments: 2, todo: 'Answer 2 comments on PR #152' }
  const data: BoardData = {
    ...BOARD,
    subtasks: BOARD.subtasks.map((x) => (x.key === 'ABC-102' ? { ...x, prs: [pr] } : x)),
    attention: [{ number: 152, url: pr.url, status: '2 comments', key: 'ABC-102' }],
  }
  const rows = allRows(board(data, 95, ['ABC-102']))
  const dotBefore = (r: Row | undefined, key: string) => r?.segs[r.segs.findIndex((x) => 'btn' in x && x.btn.key === key) - 1]
  expect(dotBefore(find(rows, 'sub-ABC-102'), 'pr-152')).toEqual({ t: '•', c: 'red' })
  expect(dotBefore(find(rows, 'sub-ABC-101'), 'pr-353')).toEqual({ t: '•', c: 'green' })
  expect(said(find(rows, 'needs')).trimEnd()).toBe('▾ Needs you  #152 2 comments')
  expect(said(find(rows, 'approved')).trimEnd()).toBe('  Approved   #353')
  expect(said(find(rows, 'ABC-102-pr-152')).trimEnd()).toMatch(/^ {3}├─ #152 +Display language[^ ]* .* +2 comments · CI running · 1 optional check failed$/)
})

test('an opened blocked subtask shows its blocker in WORK.md\'s words', () => {
  const text = 'ABC-103 overlaps PR #68. It adds the same rule. Plan: when #68 merges, check the rule; if #68 drops it, add it here.'
  const data = { ...BOARD, subtasks: BOARD.subtasks.map((x) => (x.key === 'ABC-103' ? { ...x, blocker: text, next: 'when #68 merges, check the rule' } : x)) }
  const rows = allRows(board(data, 95, ['ABC-103']))
  const lines = rows.filter((r) => r.key.startsWith('ABC-103-blocker-')).map((r) => said(r).trim())
  expect(lines.length).toBeGreaterThan(1)
  expect(lines[0]).toMatch(/^├─ ! blocked +ABC-103 overlaps PR #68\./)
  expect(lines.map((l) => l.replace(/^[│├─!\s]+(blocked\s+)?/, '')).join(' ')).toMatch(/Plan: when #68 merges, check the rule; if #68 drops it, add it here\./)
  for (const r of rows) expect(rowWidth(r)).toBeLessThan(innerWidth(95) + 1)
  fits(data, ['ABC-103'])
})

test('a long legend drops the step count, then planning, before it would overflow', () => {
  const legend = ['needs you', 'running', 'waiting', 'blocked', 'approved', 'merged'].map((label) => ({ label, count: 1, tone: 'amber' as const }))
  for (const columns of [60, 80, 95]) {
    const row = find(allRows(board({ ...BOARD, legend }, columns, [])), 'legend')!
    expect(rowWidth(row)).toBeLessThan(innerWidth(columns) + 1)
  }
})

test('a long AC range keeps a gap before its text', () => {
  const data = { ...BOARD, acceptance: { total: 7, met: 5, groups: [{ state: 'met', mark: '✓', tone: 'green' as const, acs: 'AC 1–4, 7', what: 'met in ABC-105', need: '' }] } }
  expect(said(find(allRows(board(data, 95, [])), 'acc-AC 1–4, 7'))).toBe('✓ AC 1–4, 7  met in ABC-105')
})

test('acceptance is grouped by state, not one mark per AC', () => {
  const acs = allRows(board(BOARD, 95, [])).filter((r) => r.key.startsWith('acc-') && !r.key.startsWith('acc-check-')).map(said)   // checks.test.ts
  expect(acs.length).toBe(3)
  expect(acs[0]).toMatch(/^▾ Acceptance +5 drafted · 1 waiting$/)
  expect(acs[1]).toBe('◐ AC 2–6   tests drafted in ABC-103')
  expect(acs[2]).toBe('○ AC 1     InvoiceMailed letter carries an optional footer  ·  needs 0.4.20')
  // the same at 95 columns: "needs" follows the text, it is not pushed to the edge
  expect(said(find(allRows(board(BOARD, 95, [])), 'acc-AC 1'))).toBe(acs[2])
})

// Every number a heading says is the program's (counts.rs): the rows only draw it, and with none given they say none
test('the rows draw the program\'s counts and count none themselves', () => {
  const counts = { percent: 7, subtasks: 9, planned: 5, open_prs: 8, busy: 4 }
  const data: BoardData = {
    ...BOARD, counts, planning: { ...BOARD.planning, done: false },
    acceptance: { ...BOARD.acceptance, summary: 'as the program says' }, jira: { ...BOARD.jira, new: 0, open: 7, blocked: 2 },
  }
  const KEYS = ['story', 'planning', 'subtasks', 'stack', 'acceptance', 'jira', 'sessions']
  const shut = { fold: Object.fromEntries(KEYS.map((k) => [k, false])) }
  const head = (d: BoardData, key: string) => said(cardOf(board(d, 140, [], '', shut), key)[0])
  expect(head(data, 'story')).toMatch(/ 7% · \d+ of \d+ steps /)
  expect(head(data, 'planning')).toMatch(/ 5 of \d+ done$/)
  expect(head(data, 'subtasks')).toMatch(new RegExp(' ' + BOARD.legend.map((l) => `${l.count} ${l.label}`).join(' · ') + '$'))
  expect(head(data, 'stack')).toMatch(/ 8 open PRs$/)
  expect(head(data, 'acceptance')).toMatch(/ as the program says$/)
  expect(head(data, 'jira')).toMatch(/ 7 open · 2 blocked$/)
  expect(head(data, 'sessions')).toMatch(/ · 4 busy$/)
  const open = allRows(board(data, 140, []))
  expect(said(find(open, 'bar'))).toMatch(/ 7%$/)
  expect(said(find(open, 'meta'))).toMatch(/ 9 subtasks /)
  const { counts: _counts, ...bare } = data
  const { summary: _summary, ...acceptance } = BOARD.acceptance
  const { open: _open, blocked: _blocked, ...jira } = BOARD.jira
  const none: BoardData = { ...bare, acceptance, jira: { ...jira, new: 0, tickets: jira.tickets.map(({ tone: _tone, ...t }) => t) } }
  fits(none, ['ABC-101'])
  fits(none, ['ABC-101'], shut)
  for (const view of [{}, shut]) {
    for (const row of allRows(board(none, 140, ['ABC-101'], '', view))) expect([row.key, said(row)]).not.toMatch(/undefined|NaN/)
  }
})
