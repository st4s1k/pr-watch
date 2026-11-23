// What the board tells the session (notices.ts): the news the program decided and what is left to tell (`unsaid`), a linked
// ticket's new status, and what counts as each
import { expect, test } from 'claude-code/testing'
import { comments, mergesTold, moves, prNews, unsaid, type Known } from '../hooks/notices.ts'
import type { Data, Jira, LinkedPr, NewsItem } from '../hooks/model.ts'
import { BOARD, opened, picked, settle, start, stubs, STAMPS } from './kit.ts'

const NOTICE = 'PR #353 in acme-platform (ABC-101: Add optional revision to InvoiceIssued) is merged into main. ABC-103 waited for it.'

// What is left to tell of the news the program decided (unsaid): the program decides each line, this keeps what was told
const head = (n: number) => (n === 1 ? 'News:' : `News, ${n} lines:`)
const item = (key: string, quiet = false): NewsItem => ({ key, line: 'line ' + key, ...(quiet ? { quiet: true as const } : {}) })

test('one read is one message, 8 lines at most, then "and N more"; every key is kept, 500 at most', () => {
  const many = Array.from({ length: 11 }, (_, i) => item('k' + i))
  const got = unsaid(many, [], head)
  const lines = got.text.split('\n')
  expect([lines[0], lines.length, lines.at(-1)]).toEqual(['News, 11 lines:', 1 + 8 + 1, 'and 3 more.'])
  expect(got.told).toHaveLength(11)                                                              // the last 3 are told by the count
  const old = Array.from({ length: 500 }, (_, i) => 'old ' + i)
  const kept = unsaid([item('new')], old, head).told!
  expect([kept.length, kept.at(-1), kept[0]]).toEqual([500, 'new', 'old 1'])
  expect(unsaid([item('one')], [], head).text).toBe('News:\n- line one')
})

test('the same key is told once: not again after it, and not twice in one read', () => {
  const first = unsaid([item('a'), item('a'), item('b')], [], head)
  expect(first).toEqual({ text: 'News, 2 lines:\n- line a\n- line b', told: ['a', 'b'] })
  expect(unsaid([item('a'), item('b')], first.told, head)).toEqual({ text: '', told: ['a', 'b'] })
  expect(unsaid([item('a'), item('c')], first.told, head)).toEqual({ text: 'News:\n- line c', told: ['a', 'b', 'c'] })
})

test('the first read, with no store, tells the loud items and only learns the quiet ones; a store tells both', () => {
  const list = [item('green', true), item('red'), item('skipped', true)]
  const first = unsaid(list, null, head)
  expect(first).toEqual({ text: 'News:\n- line red', told: ['green', 'red', 'skipped'] })
  expect(unsaid(list, first.told, head).text).toBe('')                                          // a reload: nothing old
  expect(unsaid([item('green2', true)], first.told, head).text).toBe('News:\n- line green2')    // a new quiet one is told with a store
  expect(unsaid([item('green', true)], null, head)).toEqual({ text: '', told: ['green'] })
  expect(unsaid([], null, head)).toEqual({ text: '', told: [] })                                // a read of nothing: the store starts
})

test('no items (nothing read, or PR Watch\'s own session) give the store back as it was', () => {
  expect(unsaid(null, null, head)).toEqual({ text: '', told: null })
  const told = ['k']
  const same = unsaid(null, told, head)
  expect(same).toEqual({ text: '', told: ['k'] })
  expect(same.told).not.toBe(told)                                                              // a copy, never the list itself
})

// The comments to tell (comments): the PRs' from the board, then the Jira ones of the card, only on this story's card
const PR_COMMENT = item('C1')
const JIRA_COMMENT = item('jira:ABC-102:1')
const WITH = (comments: NewsItem[] | null): Data => ({ ...BOARD, news: { ...BOARD.news, comments } })
const CARD_OF = (story: string): Jira => ({ ...BOARD.jira!, story, comments: [JIRA_COMMENT] })

test('the Jira comments of the story\'s own card come after the PRs\' comments', () => {
  expect(comments(WITH([PR_COMMENT]), CARD_OF(BOARD.story.key))).toEqual([PR_COMMENT, JIRA_COMMENT])
  expect(comments(WITH([]), CARD_OF(BOARD.story.key))).toEqual([JIRA_COMMENT])
})

test('the Jira comments of another story\'s card are not told: it can still be there after a pick', () => {
  expect(comments(WITH([PR_COMMENT]), CARD_OF('ABC-999'))).toEqual([PR_COMMENT])
  expect(comments(WITH([PR_COMMENT]), { ...CARD_OF(BOARD.story.key), ok: false })).toEqual([PR_COMMENT])    // a card that failed
  expect(comments(WITH([PR_COMMENT]), null)).toEqual([PR_COMMENT])
})

test('no comments to tell when nothing was read, or the program gives none (PR Watch\'s own session)', () => {
  expect(comments(WITH(null), CARD_OF(BOARD.story.key))).toBeNull()
  expect(comments({ ok: false, why: 'no story' }, CARD_OF(BOARD.story.key))).toBeNull()
  expect(comments(null, CARD_OF(BOARD.story.key))).toBeNull()
})

// A merge is told only for a PR seen open before (mergesTold); a board that was not read keeps what was open
const NEWS = (open: string[], merged: NewsItem[]) => ({ ci: null, comments: null, open, merged })

test('a merge is told only for a PR seen open before: not on the first read, not twice', () => {
  const merged = [item('pr/1'), item('pr/2')]
  const first = mergesTold(new Set(), NEWS(['pr/3'], merged))
  expect(first).toEqual({ said: [], open: new Set(['pr/3']) })                                  // the first read: every merged PR is old
  const later = mergesTold(new Set(['pr/1', 'pr/3']), NEWS(['pr/3'], merged))
  expect(later).toEqual({ said: ['line pr/1'], open: new Set(['pr/3']) })                       // only the one seen open
  expect(mergesTold(later.open, NEWS(['pr/3'], merged)).said).toEqual([])                       // read again: told once
})

test('a board that was not read keeps what was open, so a merge after it is still told', () => {
  const open = new Set(['pr/1'])
  const failed = mergesTold(open, null)
  expect(failed).toEqual({ said: [], open })
  expect(mergesTold(failed.open, NEWS([], [item('pr/1')])).said).toEqual(['line pr/1'])
})

test('a PR merged between two reads goes to Claude as the plugin\'s message, once', { timeoutMs: 20000 }, async ($, on) => {
  const { calls, clock, world } = stubs(on)
  const ui = await opened($)
  await clock.advance(2000)
  expect(calls.prompts).toEqual([])
  world.scenario = 'a PR merged'
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([NOTICE])
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(calls.prompts).toEqual([NOTICE])
})

const CARD: Jira = { ...BOARD.jira, story: 'ABC-100' }
const moved = (card: Jira, key: string, status: string): Jira => ({ ...card, tickets: card.tickets.map((t) => (t.key === key ? { ...t, status } : t)) })
const TOLD = 'ABC-200 (Consumer of the revision) moved from In QA to Done, by qa.one. ABC-100 links ABC-200 as "relates to".'

test('a linked ticket\'s new status is told; the story, its subtasks and the first read are not', () => {
  const none: Known = { story: '', status: new Map(), prs: new Map() }
  const first = moves(none, moved(CARD, 'ABC-200', 'Done'))
  expect([first.said, [...first.known.status]]).toEqual([[], [['ABC-200', 'Done']]])   // learns the linked ones only
  const seen = moves(none, CARD).known
  expect(moves(seen, moved(moved(CARD, 'ABC-100', 'Done'), 'ABC-102', 'Done')).said).toEqual([])   // the workflow's own
  const then = moves(seen, moved(CARD, 'ABC-200', 'Done'))
  expect(then.said).toEqual([TOLD.replace(', by qa.one', '')])                     // who, only when the news says
  expect(moves(then.known, moved(CARD, 'ABC-200', 'Done')).said).toEqual([])         // told once
  const news = { key: 'ABC-200', at: '11:50', who: 'qa.one', kind: 'change', what: 'status: In QA → Done', url: '' }
  expect(moves(seen, { ...moved(CARD, 'ABC-200', 'Done'), events: [...CARD.events, news] }).said).toEqual([TOLD])
  expect(moves(seen, { ...moved(CARD, 'ABC-200', 'Done'), story: 'ABC-110' }).said).toEqual([])    // another story: learns
  expect(moves(seen, { ok: false, why: 'no', tickets: [], events: [], new: 0 }).known).toBe(seen)  // a failed read forgets nothing
})

test('a linked ticket moved between two Jira reads goes to Claude as the plugin\'s message, once', { timeoutMs: 30000 }, async ($, on) => {
  const { calls, clock, world } = stubs(on, { store: picked() })
  await start($)
  await clock.advance(3000)                                                       // the first Jira read
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  const at = '2026-10-07T10:00:00+0000'                                          // ABC-200 and the subtask ABC-102 moved to Done
  world.scenario = 'a linked ticket moved to Done'
  world.stamps = { ...STAMPS, 'ABC-200': at, 'ABC-102': at }
  await clock.advance(4 * 60 * 1000)                          // the second timer's read: the first still finds the cache
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD])                                           // not ABC-102, a subtask
  await clock.advance(4 * 60 * 1000)
  await settle(clock, () => calls.prompts.length > 1, 500)
  expect(calls.prompts).toEqual([TOLD])
})

const PR: LinkedPr = { number: 44, url: 'https://github.example/acme/acme-ledger/pull/44', repo: 'acme-ledger', title: 'Show the revision on the ledger page',
  base: 'main', state: 'open', run: '' }
const RUN = 'https://github.example/acme/acme-ledger/actions/runs/950'

test('what a linked ticket\'s PR did, in a few words; nothing while it only deploys', () => {
  const as = (state: string) => ({ ...PR, state, run: state.startsWith('deploy') ? RUN : '' })
  expect(prNews(undefined, as('open'))).toBe('is a new PR, open')
  expect(prNews('open', as('deploying'))).toBe('is merged into main')
  expect(prNews('open', as('merged'))).toBe('is merged into main')
  expect(prNews('deploying', as('deployed'))).toBe('its deploy run on main ended green')
  expect(prNews('open', as('deployed'))).toBe('is merged into main, and its deploy run on main ended green')
  expect(prNews('deploying', as('deploy failed'))).toBe('its deploy run on main failed: ' + RUN)
  expect(prNews('open', as('closed'))).toBe('is closed without merging')
  expect(prNews('closed', as('open'))).toBe('is open again')
  expect([prNews('merged', as('deploying')), prNews('deploy failed', as('deploying')), prNews('open', as('open'))]).toEqual(['', '', ''])
})

test('a linked ticket\'s PRs: a change is told; its first PRs, and a read GitHub did not answer, only learn', () => {
  const withPrs = (prs: LinkedPr[] | undefined): Jira => ({ ...CARD, tickets: CARD.tickets.map((t) => (t.key === 'ABC-200' ? { ...t, prs } : t)) })
  const none: Known = { story: '', status: new Map(), prs: new Map() }
  const seen = moves(none, withPrs([PR])).known
  expect(moves(none, withPrs([{ ...PR, state: 'deployed', run: RUN }])).said).toEqual([])         // the first read learns
  const merged = moves(seen, withPrs([{ ...PR, state: 'deploying', run: RUN }]))
  expect(merged.said).toEqual(['ABC-200\'s PR #44 in acme-ledger (Show the revision on the ledger page) is merged into main. ABC-100 links ABC-200 as "relates to".'])
  const lost = moves(merged.known, withPrs(undefined))                                           // GitHub did not answer
  expect([lost.said, lost.known.prs.get('ABC-200')?.get(PR.url)]).toEqual([[], 'deploying'])
  const green = moves(lost.known, withPrs([{ ...PR, state: 'deployed', run: RUN }]))
  expect(green.said).toEqual(['ABC-200\'s PR #44 in acme-ledger (Show the revision on the ledger page) its deploy run on main ended green. ABC-100 links ABC-200 as "relates to".'])
  const other = { ...PR, number: 45, url: PR.url.replace('44', '45'), title: 'Page tests' }
  expect(moves(green.known, withPrs([{ ...PR, state: 'deployed', run: RUN }, other])).said)
    .toEqual(['ABC-200\'s PR #45 in acme-ledger (Page tests) is a new PR, open. ABC-100 links ABC-200 as "relates to".'])
  expect(moves(seen, { ...withPrs([{ ...PR, state: 'closed' }]), story: 'ABC-110' }).said).toEqual([])   // another story: learns
})

test('a linked ticket\'s PR merged and deployed between two Jira reads goes to Claude, once', { timeoutMs: 30000 }, async ($, on) => {
  const { calls, clock, world } = stubs(on, { store: picked() })
  await start($)
  await clock.advance(3000)                                                       // the first Jira read
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  world.scenario = 'a linked PR merged and deployed'
  await clock.advance(8 * 60 * 1000)                          // the timer's full read, at the first probe 4 minutes on: the probe sees no Jira change in a PR
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual(['ABC-200\'s PR #44 in acme-ledger (Show the revision on the ledger page) is merged into main, and its deploy run' +
    ' on main ended green. ABC-100 links ABC-200 as "relates to".'])
  await clock.advance(4 * 60 * 1000)
  await settle(clock, () => calls.prompts.length > 1, 500)
  expect(calls.prompts.length).toBe(1)
})
