// What the board tells the session when a required check of the story's PRs turns red or green, and when a merged PR's
// deploy run ends (checknews.ts; the program reads them, crates/ticketboard ci.rs and subtask.rs): once per check per
// head, required by GitHub's own flag, `Stale main` (a status) and `stale-main` (a job) apart. Made-up names only.
import { expect, test } from 'claude-code/testing'
import { checkNews } from '../hooks/checknews.ts'
import type { BoardData, PrCheck } from '../hooks/model.ts'
import { BOARD, opened, settle, stubs, turns } from './kit.ts'

const HEAD = '1edced6' + 'a'.repeat(33)
const HEAD2 = '9bc0d3e' + 'b'.repeat(33)
const JOB = 'https://github.example/acme/acme-invoices/actions/runs/7/job/9'
const PAGE = 'https://github.example/acme/acme-invoices/pull/152'
const LEAD = 'PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): '
const MOVED = 'main moved to c275aab: update this branch so the checks run on it'

const check = (o: Partial<PrCheck> = {}): PrCheck => ({ name: 'test', bucket: 'fail', required: true, url: JOB, note: '', ...o })
const stale = (o: Partial<PrCheck> = {}): PrCheck => check({ name: 'Stale main', url: 'https://github.example/acme/acme-invoices/actions/runs/1', note: MOVED, ...o })
const withPr = (data: BoardData, number: number, change: object): BoardData =>
  ({ ...data, subtasks: data.subtasks.map((s) => ({ ...s, prs: s.prs.map((p) => (p.number === number ? { ...p, ...change } : p)) })) })
const checks = (list: PrCheck[], head = HEAD, more: object = {}) => withPr(BOARD, 152, { head, checks: list, ...more })
const one = (line: string) => 'CI news:\n- ' + line
const names = (text: string) => text.split('\n').slice(1)

test('a required check red on a head gives one message with its job link; the same read again gives none', () => {
  const first = checkNews(checks([check()]), [])
  expect(first).toEqual({ text: one(LEAD + `test on 1edced6: red (${JOB})`), told: [`${PAGE} 1edced6 test red`] })
  expect(checkNews(checks([check()]), first.told)).toEqual({ text: '', told: first.told })
})

test('green on the same head after red gives one; the first green on a new head gives one; a skipped one says skipped', () => {
  const red = checkNews(checks([check()]), [])
  const green = checkNews(checks([check({ bucket: 'pass' })]), red.told)
  expect(green.text).toBe(one(LEAD + 'test on 1edced6: green'))
  expect(checkNews(checks([check({ bucket: 'pass' })]), green.told).text).toBe('')
  const next = checkNews(checks([check({ bucket: 'pass' })], HEAD2), green.told)
  expect(next.text).toBe(one(LEAD + 'test on 9bc0d3e: green'))
  expect(checkNews(checks([check({ bucket: 'skipping' })], HEAD2), next.told).text).toBe(one(LEAD + 'test on 9bc0d3e: skipped'))
})

test('only a check GitHub marks required is told; pending and cancelled are not', () => {
  const list = [check({ required: false }), check({ name: 'build', bucket: 'pending' }), check({ name: 'lint', bucket: 'cancel' }), check({ name: 'scan', required: false, bucket: 'pass' })]
  expect(checkNews(checks(list), [])).toEqual({ text: '', told: [] })
  expect(checkNews(checks([...list, check({ name: 'build', bucket: 'fail' })]), []).text).toBe(one(LEAD + `build on 1edced6: red (${JOB})`))
})

test('Stale main (a status) is told with its own words and the PR\'s page; stale-main (a job) is another check; each move of main is told once', () => {
  const red = checkNews(checks([stale(), check({ name: 'stale-main', bucket: 'pass' })]), [])
  expect(red.text).toBe('CI news, 2 lines:\n- ' + LEAD + `Stale main on 1edced6: red, "${MOVED}" (${PAGE})` + '\n- ' + LEAD + 'stale-main on 1edced6: green')
  expect(red.told).toEqual([`${PAGE} 1edced6 Stale main@c275aab red`, `${PAGE} 1edced6 stale-main green`])
  expect(checkNews(checks([stale()]), red.told).text).toBe('')
  const moved = checkNews(checks([stale({ note: 'main moved to d00d1e5: update this branch so the checks run on it' })]), red.told)
  expect(moved.text).toBe(one(LEAD + `Stale main on 1edced6: red, "main moved to d00d1e5: update this branch so the checks run on it" (${PAGE})`))
  const green = checkNews(checks([stale({ bucket: 'pass', note: 'Checks run on the latest main (d00d1e5)' })], HEAD2), moved.told)
  expect([green.text, green.told!.at(-1)]).toEqual([one(LEAD + 'Stale main on 9bc0d3e: green'), `${PAGE} 9bc0d3e Stale main@d00d1e5 green`])
})

test('the first read with no store tells the red ones and learns the green ones; a store tells only the new ones', () => {
  const list = [check({ name: 'build', bucket: 'pass' }), check(), check({ name: 'lint', bucket: 'skipping' })]
  const first = checkNews(checks(list), null)
  expect(first.text).toBe(one(LEAD + `test on 1edced6: red (${JOB})`))
  expect(first.told).toEqual([`${PAGE} 1edced6 build green`, `${PAGE} 1edced6 test red`, `${PAGE} 1edced6 lint skipped`])
  expect(checkNews(checks(list), first.told).text).toBe('')                                      // a reload: nothing old
  expect(checkNews(checks([...list.slice(0, 1), check({ bucket: 'pass' })]), first.told).text).toBe(one(LEAD + 'test on 1edced6: green'))
  expect(checkNews(checks([check({ bucket: 'pending' })]), null)).toEqual({ text: '', told: [] })    // a PR seen: the store starts
  expect(checkNews(BOARD, null)).toEqual({ text: '', told: null })                                // nothing read yet (GitHub did not answer)
})

test('all lines of one read are one message, 8 at most, then "and N more"; every key is kept, 500 at most', () => {
  const many = Array.from({ length: 11 }, (_, i) => check({ name: 'job' + i }))
  const got = checkNews(checks(many), [])
  const lines = got.text.split('\n')
  expect([lines[0], lines.length, lines.at(-1)]).toEqual(['CI news, 11 lines:', 1 + 8 + 1, 'and 3 more.'])
  expect(got.told).toHaveLength(11)
  const old = Array.from({ length: 500 }, (_, i) => 'old ' + i)
  const kept = checkNews(checks([check()]), old).told!
  expect([kept.length, kept.at(-1), kept[0]]).toEqual([500, `${PAGE} 1edced6 test red`, 'old 1'])
})

test('a closed or merged PR is told no checks; a session named plan- or build- is told nothing and learns nothing', () => {
  for (const state of ['MERGED', 'CLOSED']) expect(checkNews(checks([check()], HEAD, { state }), [])).toEqual({ text: '', told: [] })
  expect(checkNews(checks([check()], ''), [])).toEqual({ text: '', told: [] })                    // no head to key it by
  for (const name of ['plan-ABC-100-invoices', 'build-ABC-100']) {
    expect(checkNews({ ...checks([check()]), me: { name, sessionId: 's-own' } }, null)).toEqual({ text: '', told: null })
  }
  expect(checkNews({ ...checks([check()]), me: { name: 'ABC-100-planning', sessionId: 's-own' } }, []).text).toContain('test on 1edced6: red')
  expect(checkNews(null, ['k'])).toEqual({ text: '', told: ['k'] })
})

const RUN = 'https://github.example/acme/acme-invoices/actions/runs/424049'
const merged = (deploy?: { state: string; run: string }) => withPr(BOARD, 152, { state: 'MERGED', base: 'main', ...(deploy ? { deploy } : {}) })
const DONE = 'PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision) is merged into main, and its deploy run on main'

test('a merged PR\'s deploy run ending green gives one message, failed gives one with its link; one still running gives none', () => {
  const green = checkNews(merged({ state: 'deployed', run: RUN }), [])
  expect(green).toEqual({ text: one(`${DONE} ended green (${RUN})`), told: [`${PAGE} deployed`] })
  expect(checkNews(merged({ state: 'deployed', run: RUN }), green.told).text).toBe('')
  expect(checkNews(merged({ state: 'deploy failed', run: RUN }), green.told).text).toBe(one(`${DONE} failed (${RUN})`))
  expect(checkNews(merged({ state: 'deploying', run: RUN }), [])).toEqual({ text: '', told: [] })
  expect(checkNews(merged(), [])).toEqual({ text: '', told: [] })                                  // older than 3 days, or none yet
})

test('with no store a deploy that failed is told and one that ended green is learned; a check line and a deploy line share one message', () => {
  expect(checkNews(merged({ state: 'deployed', run: RUN }), null)).toEqual({ text: '', told: [`${PAGE} deployed`] })
  expect(checkNews(merged({ state: 'deploy failed', run: RUN }), null).text).toBe(one(`${DONE} failed (${RUN})`))
  const both = withPr(withPr(BOARD, 152, { head: HEAD, checks: [check()] }), 353, { state: 'MERGED', base: 'main', deploy: { state: 'deployed', run: RUN } })
  expect(names(checkNews(both, []).text)).toHaveLength(2)
  expect(checkNews(both, []).text.split('\n')[0]).toBe('CI news, 2 lines:')
})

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
