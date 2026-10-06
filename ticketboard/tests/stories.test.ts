// Which story the board shows: the Stories view (rows/stories.ts) and a pick; and one key with a row per repo
import { expect, test } from 'claude-code/testing'
import { allRows, board, cardWidth, innerWidth, rowWidth } from '../hooks/lines.ts'
import type { BoardData, Data, StoryRow, Subtask } from '../hooks/model.ts'
import { BOARD, command, fits, has, hasNot, lastRead, mount, opened, opens, said, start, stubs } from './kit.ts'

// A closed story with a local branch, and a branch whose key has no story folder
const CLOSED_130: StoryRow = { key: 'ABC-130', title: 'Retired export', status: 'Closed', kind: 'story', subtasks: 0, branches: ['feature/ABC-130-fix'],
  sessions: [], this: false, shown: false, closed: true }
const WORK_ONLY_120: StoryRow = { key: 'ABC-120', title: 'Archive invoices older than seven years', status: '', kind: '', subtasks: 0, branches: ['feature/ABC-120'],
  sessions: [], this: false, shown: false, closed: false }

test('the stories view: s lists the stories of the local branches, each with its branches; a press shows its board; closed ones fold', async ($, on) => {
  const { calls } = stubs(on, { board: { ...BOARD, stories: [...BOARD.stories, CLOSED_130] } })
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await has(ui, /^STORIES/)
  await has(ui, 'acme-invoices · local branches')
  await has(ui, /^this branch · ABC-103 tests/)
  await has(ui, /^Blocked/)
  await has(ui, '⎇ ABC-102')
  await has(ui, '⎇ ABC-111')
  await has(ui, 'No story folder: ABC-99, ABC-98')
  expect((await ui.find({ key: 'pick-ABC-110' }))?.props.label).toMatch(/^ABC-110  INV-8: Credit Notes Name/)
  expect(await ui.find({ key: 'pick-ABC-130' })).toBeUndefined()
  await hasNot(ui, /^SUBTASK/)
  await ui.press({ key: 'stories-closed' })
  expect(await ui.find({ key: 'pick-ABC-130' })).toBeDefined()
  await ui.press({ key: 'pick-ABC-110' })
  expect(lastRead(calls).slice(-2)).toEqual(['--key', 'ABC-110'])
  await has(ui, /^SUBTASK/)
})

test('picking the checked-out branch\'s own story follows the branch: no key is pinned', async ($, on) => {
  const { calls } = stubs(on, { board: () => ({ ...BOARD, pinned: true }) })
  await start($)
  await command($, 'ABC-110')
  const ui = await mount($)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-100' })
  expect(lastRead(calls)).not.toContain('--key')
})

test('a pick is kept for the session: a reload or a resume shows the picked story again; back to branch forgets it', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls } = stubs(on, { store: saved, board: (argv) => ({ ...BOARD, pinned: argv.includes('--key') }) })
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })
  expect(saved.get('pick:s-own')).toBe('ABC-110')
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'follow-branch' })
  expect(saved.get('pick:s-own')).toBe('')
  expect(lastRead(calls)).not.toContain('--key')
})

test('a new start reads the kept pick once it knows which session it is', async ($, on) => {
  const saved = new Map<string, unknown>([['pick:s-own', 'ABC-110']])
  const { calls } = stubs(on, { store: saved, board: (argv) => ({ ...BOARD, pinned: argv.includes('--key') }) })
  await start($)
  await command($)
  expect(lastRead(calls).slice(-2)).toEqual(['--key', 'ABC-110'])
  await command($, 'ABC-100')                                  // a key given later wins, and is kept
  expect(saved.get('pick:s-own')).toBe('ABC-100')
})

test('a story with no board keeps the pick and says why', async ($, on) => {
  let answer: Data = { ...BOARD, stories: [...BOARD.stories, WORK_ONLY_120] }
  const { calls } = stubs(on, { board: () => answer })
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  answer = { ok: false, service: 'acme-invoices', why: 'no story folder for ABC-120', stories: BOARD.stories }
  await ui.press({ key: 'pick-ABC-120' })
  expect(calls.toasts.at(-1)).toBe('No board for ABC-120: no story folder for ABC-120')
  expect(lastRead(calls)).not.toContain('--key')    // read again as before
  await has(ui, /^STORIES/)
})

test('with no story on the branch, /ticketboard opens the stories to pick one', async ($, on) => {
  const { calls } = stubs(on, { board: { ok: false, service: 'acme-invoices', why: 'no ticket key on this branch', stories: BOARD.stories } })
  await start($)
  await command($)
  expect(calls.opened).toEqual(['ticketboard'])
  expect(calls.toasts).toEqual(['No ticket board: no ticket key on this branch'])
  const ui = await mount($)
  await has(ui, /^STORIES/)
  await ui.press({ key: 'view-board' })
  await has(ui, 'no ticket key on this branch')
  expect(await ui.find({ key: 'view-stories' })).toBeDefined()
})

test('every stories row fits, the title keeps room, and back to branch shows only on a pick', () => {
  const stories: StoryRow[] = [...BOARD.stories, { key: 'ABC-1234', title: 'A very long title '.repeat(8), status: 'Ready to Test for a long time', kind: 'story',
    subtasks: 9, branches: ['feature/ABC-1234', 'feature/ABC-1235-a-very-long-suffix-for-a-follow-up', 'fix/ABC-1236'], sessions: ['one session with a long name', 'two'], this: false, shown: false, closed: false }]
  for (const columns of [60, 80, 95, 110, 140]) {
    const nodes = board({ ...BOARD, stories }, columns, [], '', { view: 'stories', showClosed: true })
    const [card, buttons] = nodes
    if (card?.k !== 'card' || buttons?.k !== 'row') throw new Error('no stories card')
    for (const r of card.rows) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
    expect(rowWidth(buttons)).toBeLessThan(cardWidth(columns) + 1)
    const pick = card.rows.find((r) => r.key === 'st-ABC-1234')?.segs.find((x) => 'btn' in x)
    expect(pick && 'btn' in pick ? pick.btn.label.length : 0).toBeGreaterThan(10 + 19)
  }
  const keys = (b: BoardData) => {
    const last = board(b, 95, [], '', { view: 'stories' }).at(-1)
    return (last && last.k === 'row' ? last.segs : []).flatMap((x) => ('btn' in x ? [x.btn.key] : []))
  }
  expect(keys(BOARD)).toEqual(['view-board', 'refresh'])
  expect(keys({ ...BOARD, pinned: true })).toEqual(['view-board', 'follow-branch', 'refresh'])
})

// One key with branches in two repos (Where: "invoices, platform"), and a branch in a repo no Where names
const home102 = BOARD.subtasks.find((s) => s.key === 'ABC-102')!
const platform102: Subtask = { ...home102, id: 'ABC-102@platform', part: 'platform', repo: '/work/acme-platform', current: false, active: false,
  steps: home102.steps.map((st) => ({ ...st, fact: ({ 'Hand over': 'PR #360 into main · CI passed', Merged: '' } as Record<string, string>)[st.name] ?? st.fact })),
  prs: [{ ...home102.prs[0]!, number: 360, url: 'https://github.example/acme/acme-platform/pull/360', title: 'Schema half' }] }
const TWO_REPOS: BoardData = {
  ...BOARD,
  subtasks: [...BOARD.subtasks.map((s) => (s.key === 'ABC-102' ? { ...s, part: 'invoices' } : s)), platform102],
  stack: [...BOARD.stack, { repo: 'acme-platform', base: 'main', nodes: [{ branch: 'feature/ABC-102', number: 360,
    url: 'https://github.example/acme/acme-platform/pull/360', key: 'ABC-102', id: 'ABC-102@platform', mine: true, title: home102.title }] }],
  unlisted: [{ repo: 'acme-billing', branches: ['feature/ABC-103-fix'] }],
}

test('a key in two repos: a row each, the repo before the title, each opens alone, every line fits', () => {
  fits(TWO_REPOS, ['ABC-102', 'ABC-102@platform'])
  const rows = allRows(board(TWO_REPOS, 95, ['ABC-102@platform']))
  const row = (key: string) => rows.find((r) => r.key === key)
  expect(rows.filter((r) => r.key.startsWith('sub-ABC-102')).map((r) => r.key)).toEqual(['sub-ABC-102', 'sub-ABC-102@platform'])
  expect(said(row('sub-ABC-102'))).toMatch(/^▎▸ ABC-102 +invoices Publish revis/)
  expect(said(row('sub-ABC-102@platform'))).toMatch(/^ ▾ ABC-102 +platform Publish revis/)
  expect(rows.some((r) => r.key === 'ABC-102@platform-Hand over')).toBe(true)
  expect(rows.some((r) => r.key === 'ABC-102-Hand over')).toBe(false)
  // the same branch name in two repos: two lines in the branches card, each with its own key
  const stack = rows.filter((r) => r.key.startsWith('stack-'))
  expect(stack.map((r) => r.key)).toContain('stack-acme-platform:feature/ABC-102')
  expect(new Set(stack.map((r) => r.key)).size).toBe(stack.length)
  expect(said(row('unlisted-acme-billing'))).toBe('Not listed acme-billing: feature/ABC-103-fix · add the repo to Where in WORK.md')
})

test('a press on the second repo\'s row opens that row only; its PR opens', async ($, on) => {
  const { calls } = stubs(on, { board: TWO_REPOS })
  const ui = await opened($)
  await ui.press({ key: 'row-ABC-102@platform' })
  await ui.press({ key: 'pr-ABC-102@platform-360' })
  expect(opens(calls)).toEqual(['https://github.example/acme/acme-platform/pull/360'])
  await has(ui, 'PR #360 into main · CI passed')
  await hasNot(ui, 'PR #152 into feature/ABC-99 · CI running')
})
