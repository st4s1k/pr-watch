// What the board tells the session about a new comment (comments.ts, reader/says.ts): a review thread, a conversation
// comment, a review, a Jira comment; once each, never an answered, resolved, bot's or the author's own
import { expect, test } from 'claude-code/testing'
import { commentNews } from '../hooks/comments.ts'
import type { BoardData, Jira, JiraEvent, PrSay } from '../hooks/model.ts'
import { prInfo } from '../hooks/reader/ci.ts'
import { BOARD, FIXTURE, opened, settle, stubs, told } from './kit.ts'

const user = (login: string) => ({ login, __typename: 'User' })
const bot = (login: string) => ({ login, __typename: 'Bot' })
const raw = (pull: object) => ({ data: { repository: { pullRequest: { author: user('dev-one'), ...pull } } } })
const thread = (id: string, last: object, more: object = {}) =>
  ({ id: 'T' + id, isResolved: false, path: 'src/Invoice.kt', line: 42, originalLine: 40, comments: { nodes: [{ id: 'C' + id, url: 'https://github.example/c' + id, body: 'Why null?', ...last }] }, ...more })
const comment = (id: string, at: string, author: object, body = 'Please add a test for this case', more: object = {}) =>
  ({ id, url: 'https://github.example/acme/acme-invoices/pull/152#issuecomment-' + id, createdAt: at, body, author, ...more })
const review = (id: string, state: string, author: object, body: string, at = '2026-11-05T10:00:00Z') =>
  ({ id, url: 'https://github.example/r' + id, state, body, submittedAt: at, author })
const keys = (pull: object) => prInfo(raw(pull)).said.map((s) => s.key)

test('a review thread from someone else is news; one the author answered, resolved, minimized or a bot wrote is not', () => {
  const pull = { reviewThreads: { nodes: [
    thread('1', { author: user('rev.one') }),
    thread('2', { author: user('dev-one') }),                       // the last word is the PR author's: answered
    thread('3', { author: user('rev.one') }, { isResolved: true }),
    thread('4', { author: user('rev.one'), isMinimized: true }),
    thread('5', { author: bot('ci[bot]') }),
    thread('6', { author: { login: 'sonar[bot]', __typename: 'User' } }),
  ] } }
  expect(keys(pull)).toEqual(['C1'])
  expect(prInfo(raw(pull)).said[0]).toEqual({ key: 'C1', id: 'T1', kind: 'thread', by: 'rev.one', where: 'src/Invoice.kt:42', text: 'Why null?', url: 'https://github.example/c1' })
  expect(prInfo(raw({ reviewThreads: { nodes: [thread('7', { author: user('rev.one') }, { line: null })] } })).said[0]!.where).toBe('src/Invoice.kt:40')   // outdated: the old line
  expect(keys({ reviewThreads: { nodes: [thread('8', { author: user('rev.one'), id: 'C9' })] } })).toEqual(['C9'])   // a reply is a new key, the thread id stays
})

test('a conversation comment is news unless the author, a bot, PR Watch or a later reply of the author answered it', () => {
  const pull = { comments: { nodes: [
    comment('a', '2026-11-05T10:00:00Z', user('rev.one')),
    comment('b', '2026-11-05T10:01:00Z', user('dev-one')),
    comment('c', '2026-11-05T10:02:00Z', bot('github-actions')),
    comment('d', '2026-11-05T10:03:00Z', user('rev.two')),
    comment('e', '2026-11-05T10:04:00Z', user('rev.two'), 'Done?', { isMinimized: true }),
    comment('f', '2026-11-05T10:05:00Z', user('rev.three'), 'Note\n\n<!-- pr-watch:fix -->'),
    comment('g', '2026-11-05T10:06:00Z', user('rev.four')),
    comment('h', '2026-11-05T10:07:00Z', user('dev-one'), 'Fixed, thanks'),                       // answers a, d and g
    comment('i', '2026-11-05T10:08:00Z', user('rev.five'), '  Why   so\nlong?  '),
  ] } }
  expect(keys(pull)).toEqual(['i'])
  expect(prInfo(raw(pull)).said[0]).toMatchObject({ kind: 'comment', id: 'i', by: 'rev.five', where: '', text: 'Why so long?' })
  expect(prInfo(raw({ comments: { nodes: [comment('j', '1', user('rev.one'), 'x'.repeat(200))] } })).said[0]!.text).toHaveLength(160)
})

test('a review that asks for changes is news; a comment review needs 5 words, an approval 9; pending, dismissed and replaced ones are not', () => {
  const nine = 'Looks good to me, thanks for the careful fix!'
  const pull = { reviews: { nodes: [
    review('a', 'CHANGES_REQUESTED', user('rev.one'), ''),
    review('b', 'COMMENTED', user('rev.two'), 'check comments'),
    review('c', 'COMMENTED', user('rev.two'), 'Some thoughts on the whole design, below'),
    review('d', 'APPROVED', user('rev.three'), 'Looks good to me'),
    review('e', 'APPROVED', user('rev.four'), nine),
    review('f', 'PENDING', user('rev.five'), 'a long text of many many words here'),
    review('g', 'DISMISSED', user('rev.five'), 'a long text of many many words here'),
    review('h', 'CHANGES_REQUESTED', user('rev.six'), 'Fix the tests', '2026-11-05T09:00:00Z'),
    review('i', 'APPROVED', user('rev.six'), '', '2026-11-05T09:30:00Z'),                       // rev.six came round
    review('j', 'CHANGES_REQUESTED', user('dev-one'), 'my own'),
  ] } }
  expect(keys(pull)).toEqual(['a', 'c', 'e'])
  expect(prInfo(raw(pull)).said.map((s) => s.kind)).toEqual(['changes', 'review', 'review'])
  const answered = { ...pull, comments: { nodes: [comment('z', '2026-11-05T10:30:00Z', user('dev-one'), 'On it')] } }
  expect(keys(answered)).toEqual([])                                                           // all submitted at 10:00, the author wrote after
})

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
const PULL = { reviewThreads: { nodes: [thread('1', { author: user('rev.one') })] } }
const TOLD_THREAD = one('PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: "Why null?" (thread T1, https://github.example/c1)')
const SEEN_JIRA = ['jira:ABC-102:0']                             // the fixture's own Jira comment, told before

test('a thread from someone else reaches Claude as the plugin\'s message once, and a reload with the store tells nothing', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN_JIRA]])
  const { calls, clock, world } = stubs(on, { store })
  const ui = await opened($)
  await clock.advance(2000)
  expect(calls.prompts).toEqual([])
  world.fake = FIXTURE.with({ pulls: { '152': PULL } })
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD_THREAD])
  expect(store.get('comments:ABC-100:invoices')).toEqual([...SEEN_JIRA, 'C1'])
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(calls.prompts).toEqual([TOLD_THREAD])                                               // once
})

test('a session started with the thread already open and the store kept is told nothing; with no store it is told the open ones', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': PULL } }), store: new Map([['comments:s-own', [...SEEN_JIRA, 'C1']]]) })
  await opened($)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([])
})

test('with no store the first reads tell every open comment once: the thread and the Jira one, which opening reads at once', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': PULL } }), store: new Map() })
  await opened($)
  await settle(clock, () => calls.prompts.join('\n').includes('Jira comment by qa.one'), 20000)   // one message, or two if the reads end apart
  await clock.advance(5000)
  const all = calls.prompts.join('\n')
  expect(all.match(/thread T1/g)).toHaveLength(1)
  expect(all.match(/Jira comment by qa.one: "QA passed on dev" \(comment 0,/g)).toHaveLength(1)
})

test('a session named plan- or build- is told nothing', async ($, on) => {
  const own = (name: string) => FIXTURE.with({ pulls: { '152': PULL } }, { '/fixture/sessions/101.json': JSON.stringify({ pid: 101, sessionId: 's-own', cwd: '/work/acme-invoices',
    kind: 'interactive', entrypoint: 'cli', name, status: 'busy', statusUpdatedAt: 999000, messagingSocketPath: '/tmp/s/101.sock', startedAt: 200 }) })
  const { calls, clock } = stubs(on, { fake: own('plan-ABC-100-invoices'), store: new Map() })
  await opened($)
  await settle(clock, () => calls.prompts.length > 0, 20000)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([])
})

test('a session that was told once as ABC-100 hears the thread when it is not PR Watch\'s', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': PULL } }), store: new Map([['comments:s-own', SEEN_JIRA]]) })
  await opened($)
  await settle(clock, () => calls.prompts.length > 0, 20000)
  expect(calls.prompts).toEqual([TOLD_THREAD])
})
