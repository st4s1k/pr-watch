// What the board tells the session (notices.ts): a merged PR, a linked ticket's new status, and what counts as each
import { expect, test } from 'claude-code/testing'
import { merges, moves, prNews, type Known } from '../hooks/notices.ts'
import type { BoardData, Jira, LinkedPr } from '../hooks/model.ts'
import { BOARD, FIXTURE, opened, picked, settle, start, stubs } from './kit.ts'

const NOTICE = 'PR #353 in acme-platform (ABC-101: Add optional language to InvoiceMailed) is merged into main. ABC-103 waited for it.'
const merged = (data: BoardData, n: number): BoardData =>
  ({ ...data, subtasks: data.subtasks.map((s) => ({ ...s, prs: s.prs.map((p) => (p.number === n ? { ...p, state: 'MERGED' } : p)) })) })

test('a merge is a PR seen open that is merged now; the first read only learns what is open', () => {
  const first = merges(new Set(), merged(BOARD, 353))
  expect(first.said).toEqual([])                                // merged before anything was seen: old news
  const open = merges(new Set(), BOARD).open
  expect(open.has('https://github.example/acme/acme-platform/pull/353')).toBe(true)
  const then = merges(open, merged(BOARD, 353))
  expect(then.said).toEqual([NOTICE])
  expect(then.open.has('https://github.example/acme/acme-platform/pull/353')).toBe(false)
  expect(merges(then.open, merged(BOARD, 353)).said).toEqual([])                 // told once
  expect(merges(open, { ok: false, why: 'no' }).open).toEqual(open)              // a failed read forgets nothing
})

test('a PR merged between two reads goes to Claude as the plugin\'s message, once', async ($, on) => {
  const { calls, clock, world } = stubs(on)
  const ui = await opened($)
  await clock.advance(2000)
  expect(calls.prompts).toEqual([])
  world.fake = FIXTURE.with({ prs: { ...FIXTURE.f.prs!, 'feature/ABC-101': { ...FIXTURE.f.prs!['feature/ABC-101']!, state: 'MERGED' } } })
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([NOTICE])
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(calls.prompts).toEqual([NOTICE])
})

const CARD: Jira = { ...BOARD.jira, story: 'ABC-100' }
const moved = (card: Jira, key: string, status: string): Jira => ({ ...card, tickets: card.tickets.map((t) => (t.key === key ? { ...t, status } : t)) })
const TOLD = 'ABC-200 (Template of the language) moved from In QA to Done, by qa.one. ABC-100 links ABC-200 as "relates to".'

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
  const jira = FIXTURE.f.jira!
  const set = (key: string, status: string) => ({ ...jira.issues![key]!, status, updated: '2026-10-07T10:00:00+0000' })
  const change = { at: '2026-10-07T10:00:00+0000', who: 'qa.one', kind: 'change' as const, field: 'status', from: 'In QA', to: 'Done',
    url: 'https://jira.example/browse/ABC-200' }
  world.fake = FIXTURE.with({ jira: { issues: { ...jira.issues, 'ABC-200': set('ABC-200', 'Done'), 'ABC-102': set('ABC-102', 'Done') },
    events: { ...jira.events, 'ABC-200': [...jira.events!['ABC-200']!, change] } } })
  await clock.advance(4 * 60 * 1000)                          // the second timer's read: the first still finds the cache
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD])                                           // not ABC-102, a subtask
  await clock.advance(4 * 60 * 1000)
  await settle(clock, () => calls.prompts.length > 1, 500)
  expect(calls.prompts).toEqual([TOLD])
})

const PR: LinkedPr = { number: 44, url: 'https://github.example/acme/acme-ledger/pull/44', repo: 'acme-ledger', title: 'Show the language on the ledger page',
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
  expect(merged.said).toEqual(['ABC-200\'s PR #44 in acme-ledger (Show the language on the ledger page) is merged into main. ABC-100 links ABC-200 as "relates to".'])
  const lost = moves(merged.known, withPrs(undefined))                                           // GitHub did not answer
  expect([lost.said, lost.known.prs.get('ABC-200')?.get(PR.url)]).toEqual([[], 'deploying'])
  const green = moves(lost.known, withPrs([{ ...PR, state: 'deployed', run: RUN }]))
  expect(green.said).toEqual(['ABC-200\'s PR #44 in acme-ledger (Show the language on the ledger page) its deploy run on main ended green. ABC-100 links ABC-200 as "relates to".'])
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
  const prs = FIXTURE.f.key_prs!['ABC-200']!.map((p) => (p.number === 44 ? { ...p, state: 'MERGED', mergedAt: '2026-10-07T10:00:00Z' } : p))
  const run = { databaseId: 950, status: 'completed', conclusion: 'success', workflowName: 'Pack / Deploy', headSha: 'c3', createdAt: '2026-10-07T10:00:40Z', url: RUN }
  const ledger = 'github.example/acme/acme-ledger'
  world.fake = FIXTURE.with({ key_prs: { 'ABC-200': prs }, push_runs: { [ledger]: [run, ...FIXTURE.f.push_runs![ledger]!] } })
  await clock.advance(8 * 60 * 1000)                          // the timer's full read, at the first probe 4 minutes on: the probe sees no Jira change in a PR
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual(['ABC-200\'s PR #44 in acme-ledger (Show the language on the ledger page) is merged into main, and its deploy run' +
    ' on main ended green. ABC-100 links ABC-200 as "relates to".'])
  await clock.advance(4 * 60 * 1000)
  await settle(clock, () => calls.prompts.length > 1, 500)
  expect(calls.prompts.length).toBe(1)
})
