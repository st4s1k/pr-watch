// What the board tells the session about a new comment, from the first read to the prompt. The program decides each line
// (news.rs, tested in its crate; says.rs reads them): a review thread, a conversation comment, a review, a Jira comment;
// once each, never an answered, resolved, bot's or the author's own
import { expect, test } from 'claude-code/testing'
import { opened, settle, stubs } from './kit.ts'

const one = (line: string) => 'A new comment to answer:\n- ' + line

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
