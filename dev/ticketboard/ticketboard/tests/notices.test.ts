// What the board tells the session (notices.ts): the news the program decided and what is left to tell (`unsaid`), and the
// Jira news the program decides (moves.rs, whose own tests are in src/tests/moves.rs; here the engine answers it as recorded)
import { expect, test } from 'claude-code/testing'
import { comments, mergesTold, unsaid } from '../hooks/notices.ts'
import type { Data, Jira, NewsItem } from '../hooks/model.ts'
import { BOARD, called, opened, picked, settle, start, stubs, STAMPS } from './kit.ts'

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
  expect(comments({ ok: false, sig: '', why: 'no story' }, CARD_OF(BOARD.story.key))).toBeNull()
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

const TOLD = 'ABC-200 (Consumer of the revision) moved from In QA to Done, by qa.one. ABC-100 links ABC-200 as "relates to".'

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

// A call for the Jira news that fails (an older program has no `moves` until setup) or a card that was not read: the hooks keep
// what they knew, so the next card tells the change and is not counted as a first read
const MOVED_AT = '2026-10-07T10:00:00+0000'
const movedStamps = (at: string) => ({ ...STAMPS, 'ABC-200': at, 'ABC-102': MOVED_AT })

test('a Jira read that failed does not make the next card a first read: the move is still told', { timeoutMs: 30000 }, async ($, on) => {
  const { calls, clock, world } = stubs(on, { store: picked() })
  await start($)
  await clock.advance(3000)                                                       // the first Jira read
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  world.scenario = 'a linked ticket moved to Done'
  world.stamps = movedStamps(MOVED_AT)
  world.fails = { jira: 'Jira said 503' }
  await clock.advance(4 * 60 * 1000)                                              // the read the change brings fails
  await settle(clock, () => called(calls, 'moves').length > 1)
  expect(calls.prompts).toEqual([])
  delete world.fails
  await clock.advance(4 * 60 * 1000)                                              // the failed card asks again: the move is read
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD])
})

test('a failed call for the Jira news keeps what was known: the next card tells the change', { timeoutMs: 30000 }, async ($, on) => {
  const { calls, clock, world } = stubs(on, { store: picked() })
  await start($)
  await clock.advance(3000)                                                       // the first Jira read
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''))
  world.scenario = 'a linked ticket moved to Done'
  world.stamps = movedStamps(MOVED_AT)
  world.fails = { moves: 'usage' }                                                // as an older program answers
  await clock.advance(4 * 60 * 1000)
  await settle(clock, () => called(calls, 'moves').length > 1)
  expect(calls.prompts).toEqual([])
  delete world.fails
  world.stamps = movedStamps('2026-10-07T11:00:00+0000')                          // Jira moved again: one more card
  await clock.advance(4 * 60 * 1000)
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD])
})
