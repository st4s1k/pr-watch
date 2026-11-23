// What the board tells the session about a new comment (comments.ts; the program reads them, crates/ticketboard says.rs):
// a review thread, a conversation comment, a review, a Jira comment; once each, never an answered, resolved, bot's or the
// author's own
import { expect, test } from 'claude-code/testing'
import { commentNews } from '../hooks/comments.ts'
import type { BoardData, Jira, JiraEvent, PrSay } from '../hooks/model.ts'
import { BOARD, opened, settle, stubs } from './kit.ts'

const say = (o: Partial<PrSay> = {}): PrSay => ({ key: 'C1', id: 'T1', kind: 'thread', by: 'rev.one', where: 'src/Invoice.kt:42', text: 'Why null?',
  url: 'https://github.example/c1', ...o })
const withSays = (data: BoardData, number: number, said: PrSay[], state = 'OPEN'): BoardData =>
  ({ ...data, subtasks: data.subtasks.map((s) => ({ ...s, prs: s.prs.map((p) => (p.number === number ? { ...p, said, state } : p)) })) })
const THREAD = 'PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: "Why null?" (thread T1, https://github.example/c1)'
const one = (line: string) => 'A new comment to answer:\n- ' + line

test('a new thread gives one message; the same read again gives none; a reply is news again', () => {
  const data = withSays(BOARD, 152, [say()])
  const first = commentNews(data, null, [])
  expect(first).toEqual({ text: one(THREAD), told: ['C1'] })
  expect(commentNews(data, null, first.told)).toEqual({ text: '', told: first.told })
  const reply = commentNews(withSays(BOARD, 152, [say({ key: 'C2' })]), null, first.told)
  expect([reply.text, reply.told]).toEqual([one(THREAD), ['C1', 'C2']])
  expect(commentNews(withSays(BOARD, 152, []), null, first.told).text).toBe('')                 // answered or resolved: gone
})

test('the other kinds name the PR, the author, the first words, and the id with its link', () => {
  const data = withSays(BOARD, 152, [
    say({ key: 'k1', id: 'k1', kind: 'comment', by: 'rev.two', where: '', text: 'Add a test', url: 'https://github.example/k1' }),
    say({ key: 'k2', id: 'k2', kind: 'changes', by: 'rev.three', where: '', text: '', url: 'https://github.example/k2' }),
    say({ key: 'k3', id: 'k3', kind: 'review', by: 'rev.four', where: '', text: 'Some thoughts', url: 'https://github.example/k3' }),
  ])
  const head = 'PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): '
  expect(commentNews(data, null, []).text).toBe([
    '3 new comments to answer:',
    `- ${head}conversation comment by rev.two: "Add a test" (comment k1, https://github.example/k1)`,
    `- ${head}review asking for changes by rev.three (review k2, https://github.example/k2)`,
    `- ${head}review by rev.four: "Some thoughts" (review k3, https://github.example/k3)`,
  ].join('\n'))
})

test('a merged PR is told nothing; a session named plan- or build- is told nothing; neither learns', () => {
  const data = withSays(BOARD, 152, [say()])
  expect(commentNews(withSays(BOARD, 152, [say()], 'MERGED'), null, [])).toEqual({ text: '', told: [] })
  for (const name of ['plan-ABC-100-invoices', 'build-ABC-100']) {
    expect(commentNews({ ...data, me: { name, sessionId: 's-own' } }, null, null)).toEqual({ text: '', told: null })
  }
  expect(commentNews({ ...data, me: { name: 'ABC-100-planning', sessionId: 's-own' } }, null, []).text).toBe(one(THREAD))   // a name that only contains it
})

test('the first read with no store tells the open ones in one message, 8 at most, then "and N more"; a store tells only new ones', () => {
  const many = Array.from({ length: 11 }, (_, i) => say({ key: 'C' + i, id: 'T' + i, text: 'Why ' + i }))
  const first = commentNews(withSays(BOARD, 152, many), null, null)
  const lines = first.text.split('\n')
  expect([lines[0], lines.length, lines.at(-1)]).toEqual(['11 new comments to answer:', 1 + 8 + 1, 'and 3 more.'])
  expect(first.told).toEqual(many.map((s) => s.key))                                           // all 11 are told, the last 3 by the count
  const more = commentNews(withSays(BOARD, 152, [...many, say({ key: 'C11', id: 'T11' })]), null, first.told)
  expect([more.text.split('\n')[0], more.told?.length]).toEqual(['A new comment to answer:', 12])
  expect(commentNews(withSays(BOARD, 152, []), null, null)).toEqual({ text: '', told: [] })    // nothing open: the store starts empty
})

const JCARD: Jira = { ...BOARD.jira!, story: 'ABC-100', events: [] }
const comment_ = (key: string, who: string, what: string, id: string, kind: JiraEvent['kind'] = 'comment') =>
  ({ key, at: '09:05', who, kind, what: kind === 'comment' ? 'comment: ' + what : what, url: `https://jira.example/browse/${key}?focusedCommentId=${id}` })
const cardWith = (...events: ReturnType<typeof comment_>[]): Jira => ({ ...JCARD, events })

test('a Jira comment by someone else on a subtask or the story is news; by "you", on a linked ticket, or a change is not', () => {
  const card = cardWith(
    comment_('ABC-102', 'qa.one', 'QA passed on dev', '63117'),
    comment_('ABC-100', 'pm.one', 'Is the date fixed?', '63118'),
    comment_('ABC-103', 'you', 'Picking this up', '7'),
    comment_('ABC-200', 'qa.two', 'Other team talking', '8'),
    comment_('ABC-102', 'qa.one', 'status: Open → Done', '9', 'change'),
  )
  const got = commentNews(BOARD, card, [])
  expect(got.text).toBe([
    '2 new comments to answer:',
    '- ABC-102 (Publish revision): Jira comment by qa.one: "QA passed on dev" (comment 63117, https://jira.example/browse/ABC-102?focusedCommentId=63117)',
    '- ABC-100 (InvoiceIssued Reports the Revision It Reflects): Jira comment by pm.one: "Is the date fixed?" (comment 63118, https://jira.example/browse/ABC-100?focusedCommentId=63118)',
  ].join('\n'))
  expect(got.told).toEqual(['jira:ABC-102:63117', 'jira:ABC-100:63118'])
  expect(commentNews(BOARD, card, got.told).text).toBe('')                                      // once
  expect(commentNews(BOARD, { ...card, story: 'ABC-999' }, []).text).toBe('')                   // the card of another story
  expect(commentNews(BOARD, { ok: false, why: 'no', tickets: [], events: [], new: 0 }, []).text).toBe('')
})

// The whole path: GitHub's answer in a read, the timer, the session's prompt
const TOLD_THREAD = one('PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: "Why null?" (thread T1, https://github.example/c1)')
const SEEN_JIRA = ['jira:ABC-102:1']                             // the fixture's own Jira comment, told before

test('a thread from someone else reaches Claude as the plugin\'s message once, and a reload with the store tells nothing', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN_JIRA]])
  const { calls, clock, world } = stubs(on, { store })
  const ui = await opened($)
  await clock.advance(2000)
  expect(calls.prompts).toEqual([])
  world.scenario = 'a thread'
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD_THREAD])
  expect(store.get('comments:ABC-100:invoices')).toEqual([...SEEN_JIRA, 'C1'])
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(calls.prompts).toEqual([TOLD_THREAD])                                               // once
})

test('a session started with the thread already open and the store kept is told nothing; with no store it is told the open ones', async ($, on) => {
  const { calls, clock } = stubs(on, { scenario: 'a thread', store: new Map([['comments:s-own', [...SEEN_JIRA, 'C1']]]) })
  await opened($)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([])
})

test('with no store the first reads tell every open comment once: the thread and the Jira one, which opening reads at once', async ($, on) => {
  const { calls, clock } = stubs(on, { scenario: 'a thread', store: new Map() })
  await opened($)
  await settle(clock, () => calls.prompts.join('\n').includes('Jira comment by qa.one'), 20000)   // one message, or two if the reads end apart
  await clock.advance(5000)
  const all = calls.prompts.join('\n')
  expect(all.match(/thread T1/g)).toHaveLength(1)
  expect(all.match(/Jira comment by qa.one: "QA passed on dev" \(comment 1,/g)).toHaveLength(1)
})

test('a session named plan- or build- is told nothing', { timeoutMs: 20000 }, async ($, on) => {
  const { calls, clock } = stubs(on, { scenario: 'a thread, session named plan-ABC-100-invoices', store: new Map() })
  await opened($)
  await settle(clock, () => calls.prompts.length > 0, 20000)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([])
})

test('a session that was told once as ABC-100 hears the thread when it is not PR Watch\'s', async ($, on) => {
  const { calls, clock } = stubs(on, { scenario: 'a thread', store: new Map([['comments:s-own', SEEN_JIRA]]) })
  await opened($)
  await settle(clock, () => calls.prompts.length > 0, 20000)
  expect(calls.prompts).toEqual([TOLD_THREAD])
})
