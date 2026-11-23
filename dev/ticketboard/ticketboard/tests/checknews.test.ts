// What the board tells the session when a required check of the story's PRs turns red or green, and when a merged PR's
// deploy run ends, from the first read to the prompt. The program decides each line (news.rs, tested in its crate, as
// `unsaid` keeps the told keys in notices.test.ts): once per check per head, required by GitHub's own flag, `Stale main`
// (a status) and `stale-main` (a job) apart. Made-up names only.
import { expect, test } from 'claude-code/testing'
import { opened, settle, stubs, turns } from './kit.ts'

const JOB = 'https://github.example/acme/acme-invoices/actions/runs/7/job/9'
const PAGE = 'https://github.example/acme/acme-invoices/pull/152'
const LEAD = 'PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): '
const one = (line: string) => 'CI news:\n- ' + line

// The whole path: GitHub's answer in a read, the timer, the session's prompt
const SEEN = ['jira:ABC-102:1']                                                                   // the fixture's own Jira comment, told before
const RED = 'a required check red'                                                          // the world: its test check, required, on its head, failed
const GREEN = `${PAGE} 1edced6 stale-main green`                                                 // the job the fixture's PR 152 has, required and green
const TOLD = one(LEAD + `test on 1edced6: red (${JOB})`)

test('a required check that turns red reaches Claude as the plugin\'s message once; a reload with the store tells nothing', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN], ['ci:s-own', [GREEN]]])
  const { calls, clock, world } = stubs(on, { store })
  const ui = await opened($)
  await clock.advance(2000)
  expect(calls.prompts).toEqual([])
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD])
  expect(store.get('ci:ABC-100:invoices')).toEqual([GREEN, `${PAGE} 1edced6 test red`])
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(calls.prompts).toEqual([TOLD])                                                          // once
})

test('a session started with the check already red and the store kept is told nothing', async ($, on) => {
  const { calls, clock } = stubs(on, { scenario: RED, store: new Map<string, unknown>([['comments:s-own', SEEN], ['ci:s-own', [GREEN, `${PAGE} 1edced6 test red`]]]) })
  await opened($)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([])
})

test('with no store the first read tells the red check and learns the green ones', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN]])
  const { calls, clock } = stubs(on, { scenario: RED, store })
  await opened($)
  await settle(clock, () => calls.prompts.length > 0, 20000)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([TOLD])
  expect(store.get('ci:ABC-100:invoices')).toEqual([GREEN, `${PAGE} 1edced6 test red`])
})

// News built while a turn runs (notices.ts): held for the turn's next step of tools or its end; one message at idle
const inTurn = async ($: Parameters<typeof opened>[0], on: Parameters<typeof stubs>[0], extra: object = {}) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN], ['ci:s-own', [GREEN]]])
  const s = stubs(on, { store, ...extra })
  const turn = turns($, on)
  const ui = await opened($)
  await s.clock.advance(2000)                                    // the first read only learns what is open
  await turn.begin()
  return { ...s, turn, ui, store }
}

test('news built in a turn waits for its end, and a turn with no tool call still gets it', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  expect(calls.prompts).toEqual([])
  await turn.end()
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 1edced6')
  expect(calls.prompts[0]).toContain('red')
})

test('two news of one turn come as one message', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.scenario = 'a required check red, a PR merged'
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  await turn.end()
  await settle(clock, () => calls.prompts.length > 0)
  await clock.advance(2000)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 1edced6')
  expect(calls.prompts[0]).toContain('is merged into')
})

test('a red then a green of one check on one head tells only the green', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  world.scenario = 'a required check green again'
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  await turn.end()
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('green')
  expect(calls.prompts[0]).not.toContain('red')
})

test('news about a replaced head is not told', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  world.scenario = 'a PR with a new head'
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  await turn.end()
  await clock.advance(5000)
  expect(calls.prompts.filter((p) => p.includes('1edced6'))).toEqual([])
})

test('news told through PostToolBatch is not told again at idle', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  const got = await turn.batch()
  expect((got.additionalContext || []).join('\n')).toContain('test on 1edced6')
  await turn.end()
  await clock.advance(3000)
  expect(calls.prompts).toEqual([])
})

test('a subagent\'s step and turn end get no news', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  expect((await turn.batch('a1')).additionalContext).toBeUndefined()
  await turn.begin('sub1')
  await turn.end('a1', 'sub1')
  await clock.advance(3000)
  expect(calls.prompts).toEqual([])
  expect(((await turn.batch()).additionalContext || []).join('\n')).toContain('test on 1edced6')
})

test('a comment and a CI line built in one turn come as one message', async ($, on) => {
  const { calls, clock } = stubs(on, { scenario: RED, store: new Map<string, unknown>() })
  const turn = turns($, on)
  await opened($)
  await turn.begin()
  await clock.advance(20000)
  expect(calls.prompts).toEqual([])
  await turn.end()
  await settle(clock, () => calls.prompts.length > 0)
  await clock.advance(5000)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('CI news')
  expect(calls.prompts[0]).toContain('QA passed on dev')
})

test('a subagent turn that starts after the main turn ended does not hold the news', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  await turn.end()
  await turn.begin('sub1')                                       // a background subagent's turn: turn.start has no agentId
  await turn.end('a1', 'sub1')
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 1edced6')
})

test('news that comes while a background subagent still runs reaches the idle main session', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  await turn.end()
  await turn.begin('sub1')                                       // the subagent's turn.start does not say it is a subagent's
  await turn.step('sub1', 'a1')                                  // its first step does
  world.scenario = RED
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 1edced6')
})
