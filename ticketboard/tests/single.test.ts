// A ticket with no subtasks (a task, a bug): no subtask table in WORK.md and none in its export. It is its own one
// subtask: its branch, PR and CI make that row, its ACs follow that PR, and planning is over once its branch exists.
import { expect, test } from 'claude-code/testing'
import { board as layout } from '../hooks/lines.ts'
import { cardOf, fits, said } from './kit.ts'
import { board, FAKE, TICKETS } from './readkit.ts'

const FOLDER = TICKETS + '/acme-invoices/ABC-140'
// Written by hand: no subtask table, no Build order, no Todo
const WORK_MD = `# ABC-140 — INV-9: Refund Notes Carry Their Reason

Story · one change in invoices

## Scope

- Refund notes carry their reason.

## Done

- [x] Branch pushed, PR #400 opened.

## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | a refund note carries its reason | \`RefundNoteTest#carriesReason\` | ABC-140 |
`
const PR = { number: 400, state: 'OPEN', baseRefName: 'main', headRefOid: 'abc400', title: '[ABC-140] Refund notes carry their reason',
  url: 'https://github.example/acme/acme-invoices/pull/400' }
const ON_IT = FAKE.with({ head: 'feature/ABC-140', local: ['feature/ABC-140', 'main'], refs: { ...FAKE.f.refs, 'acme-invoices': ['feature/ABC-140', 'main'] },
  prs: { 'feature/ABC-140': PR }, runs: {}, tests: ['RefundNoteTest#carriesReason'] }, { [FOLDER + '/WORK.md']: WORK_MD })

test('a ticket with no subtasks is its own one subtask: its branch and PR, planning over, its AC on its PR', async () => {
  const b = await board({ facts: ON_IT })
  expect(b.subtasks.map((s) => [s.key, s.title, s.current, s.branch, s.pr?.number, s.state]))
    .toEqual([['ABC-140', 'INV-9: Refund Notes Carry Their Reason', true, 'feature/ABC-140', 400, 'in review · PR #400']])
  expect([b.planning.done, b.next, b.status]).toEqual([true, 'Get PR #400 reviewed (ABC-140)', 'ABC-140 · 5/6 · 140 in review'])
  expect(b.acceptance.groups.map((g) => [g.state, g.acs, g.what])).toEqual([['tested', 'AC 1', 'tested in ABC-140 (#400)']])
  fits(b)
  expect(said(cardOf(layout(b, 95), 'story').find((r) => r.key === 'meta'))).toBe('INV-9  ·  story  ·  no subtasks  ·  on feature/ABC-140')
})

test('with no branch yet the ticket\'s row is to do and planning goes on', async () => {
  const b = await board({ key: 'ABC-140' })
  expect([b.subtasks.map((s) => [s.key, s.has_branch, s.state]), b.planning.done, b.next]).toEqual([[['ABC-140', false, 'to do']], false, 'Check the architecture'])
})
