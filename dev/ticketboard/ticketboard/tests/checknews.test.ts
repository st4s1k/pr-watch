// What the board tells the session when a required check of the story's PRs turns red or green, and when a merged PR's
// deploy run ends (checknews.ts, reader/ci.ts's prInfo, reader/subtask.ts): once per check per head, required by
// GitHub's own flag, `Stale main` (a status) and `stale-main` (a job) apart. Made-up names only.
import { expect, test } from 'claude-code/testing'
import { checkNews } from '../hooks/checknews.ts'
import type { BoardData, PrCheck } from '../hooks/model.ts'
import { prInfo } from '../hooks/reader/ci.ts'
import { BOARD, FIXTURE, opened, settle, stubs, turns } from './kit.ts'
import { board, FAKE, sub } from './readkit.ts'

const HEAD = '5630c9f' + 'a'.repeat(33)
const HEAD2 = '9bc0d3e' + 'b'.repeat(33)
const JOB = 'https://github.example/acme/acme-invoices/actions/runs/7/job/9'
const PAGE = 'https://github.example/acme/acme-invoices/pull/152'
const LEAD = 'PR #152 in acme-invoices (ABC-102: Display language from invoices.language): '
const MOVED = 'main moved to 4450d05: update this branch so the checks run on it'

const check = (o: Partial<PrCheck> = {}): PrCheck => ({ name: 'test', bucket: 'fail', required: true, url: JOB, note: '', ...o })
const stale = (o: Partial<PrCheck> = {}): PrCheck => check({ name: 'Stale main', url: 'https://github.example/acme/acme-invoices/actions/runs/1', note: MOVED, ...o })
const withPr = (data: BoardData, number: number, change: object): BoardData =>
  ({ ...data, subtasks: data.subtasks.map((s) => ({ ...s, prs: s.prs.map((p) => (p.number === number ? { ...p, ...change } : p)) })) })
const checks = (list: PrCheck[], head = HEAD, more: object = {}) => withPr(BOARD, 152, { head, checks: list, ...more })
const one = (line: string) => 'CI news:\n- ' + line
const names = (text: string) => text.split('\n').slice(1)

// GitHub's answer
const user = (login: string) => ({ login, __typename: 'User' })
const run = (name: string, conclusion: string, required = true, status = 'COMPLETED') =>
  ({ __typename: 'CheckRun', name, status, conclusion, detailsUrl: 'https://github.example/job/' + name, isRequired: required })
const status = (context: string, state: string, description: string, required = true) =>
  ({ __typename: 'StatusContext', context, state, description, targetUrl: 'https://github.example/status/' + context, isRequired: required })
const raw = (nodes: object[], oid = HEAD) =>
  ({ data: { repository: { pullRequest: { author: user('dev-one'), commits: { nodes: [{ commit: { oid, statusCheckRollup: { contexts: { nodes } } } }] } } } } })

test('prInfo: the head is the checks\' own commit; each check keeps its link and a status its words; skipped has its own bucket', () => {
  const got = prInfo(raw([run('test', 'FAILURE'), run('build', 'SKIPPED'), run('lint', 'CANCELLED', false), run('scan', 'SUCCESS', false, 'IN_PROGRESS'),
    status('Stale main', 'FAILURE', MOVED), status('ok', 'SUCCESS', ''), status('wait', 'EXPECTED', '')]))
  expect(got.head).toBe(HEAD)
  expect(got.checks).toEqual([
    { name: 'test', bucket: 'fail', required: true, url: 'https://github.example/job/test' },
    { name: 'build', bucket: 'skipping', required: true, url: 'https://github.example/job/build' },
    { name: 'lint', bucket: 'cancel', required: false, url: 'https://github.example/job/lint' },
    { name: 'scan', bucket: 'pending', required: false, url: 'https://github.example/job/scan' },
    { name: 'Stale main', bucket: 'fail', required: true, url: 'https://github.example/status/Stale main', note: MOVED },
    { name: 'ok', bucket: 'pass', required: true, url: 'https://github.example/status/ok', note: '' },
    { name: 'wait', bucket: 'pending', required: true, url: 'https://github.example/status/wait', note: '' },
  ])
  expect(prInfo({}).head).toBe('')
})

test('a required check red on a head gives one message with its job link; the same read again gives none', () => {
  const first = checkNews(checks([check()]), [])
  expect(first).toEqual({ text: one(LEAD + `test on 5630c9f: red (${JOB})`), told: [`${PAGE} 5630c9f test red`] })
  expect(checkNews(checks([check()]), first.told)).toEqual({ text: '', told: first.told })
})

test('green on the same head after red gives one; the first green on a new head gives one; a skipped one says skipped', () => {
  const red = checkNews(checks([check()]), [])
  const green = checkNews(checks([check({ bucket: 'pass' })]), red.told)
  expect(green.text).toBe(one(LEAD + 'test on 5630c9f: green'))
  expect(checkNews(checks([check({ bucket: 'pass' })]), green.told).text).toBe('')
  const next = checkNews(checks([check({ bucket: 'pass' })], HEAD2), green.told)
  expect(next.text).toBe(one(LEAD + 'test on 9bc0d3e: green'))
  expect(checkNews(checks([check({ bucket: 'skipping' })], HEAD2), next.told).text).toBe(one(LEAD + 'test on 9bc0d3e: skipped'))
})

test('only a check GitHub marks required is told; pending and cancelled are not', () => {
  const list = [check({ required: false }), check({ name: 'build', bucket: 'pending' }), check({ name: 'lint', bucket: 'cancel' }), check({ name: 'scan', required: false, bucket: 'pass' })]
  expect(checkNews(checks(list), [])).toEqual({ text: '', told: [] })
  expect(checkNews(checks([...list, check({ name: 'build', bucket: 'fail' })]), []).text).toBe(one(LEAD + `build on 5630c9f: red (${JOB})`))
})

test('Stale main (a status) is told with its own words and the PR\'s page; stale-main (a job) is another check; each move of main is told once', () => {
  const red = checkNews(checks([stale(), check({ name: 'stale-main', bucket: 'pass' })]), [])
  expect(red.text).toBe('CI news, 2 lines:\n- ' + LEAD + `Stale main on 5630c9f: red, "${MOVED}" (${PAGE})` + '\n- ' + LEAD + 'stale-main on 5630c9f: green')
  expect(red.told).toEqual([`${PAGE} 5630c9f Stale main@4450d05 red`, `${PAGE} 5630c9f stale-main green`])
  expect(checkNews(checks([stale()]), red.told).text).toBe('')
  const moved = checkNews(checks([stale({ note: 'main moved to d00d1e5: update this branch so the checks run on it' })]), red.told)
  expect(moved.text).toBe(one(LEAD + `Stale main on 5630c9f: red, "main moved to d00d1e5: update this branch so the checks run on it" (${PAGE})`))
  const green = checkNews(checks([stale({ bucket: 'pass', note: 'Checks run on the latest main (d00d1e5)' })], HEAD2), moved.told)
  expect([green.text, green.told!.at(-1)]).toEqual([one(LEAD + 'Stale main on 9bc0d3e: green'), `${PAGE} 9bc0d3e Stale main@d00d1e5 green`])
})

test('the first read with no store tells the red ones and learns the green ones; a store tells only the new ones', () => {
  const list = [check({ name: 'build', bucket: 'pass' }), check(), check({ name: 'lint', bucket: 'skipping' })]
  const first = checkNews(checks(list), null)
  expect(first.text).toBe(one(LEAD + `test on 5630c9f: red (${JOB})`))
  expect(first.told).toEqual([`${PAGE} 5630c9f build green`, `${PAGE} 5630c9f test red`, `${PAGE} 5630c9f lint skipped`])
  expect(checkNews(checks(list), first.told).text).toBe('')                                      // a reload: nothing old
  expect(checkNews(checks([...list.slice(0, 1), check({ bucket: 'pass' })]), first.told).text).toBe(one(LEAD + 'test on 5630c9f: green'))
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
  expect([kept.length, kept.at(-1), kept[0]]).toEqual([500, `${PAGE} 5630c9f test red`, 'old 1'])
})

test('a closed or merged PR is told no checks; a session named plan- or build- is told nothing and learns nothing', () => {
  for (const state of ['MERGED', 'CLOSED']) expect(checkNews(checks([check()], HEAD, { state }), [])).toEqual({ text: '', told: [] })
  expect(checkNews(checks([check()], ''), [])).toEqual({ text: '', told: [] })                    // no head to key it by
  for (const name of ['plan-ABC-100-invoices', 'build-ABC-100']) {
    expect(checkNews({ ...checks([check()]), me: { name, sessionId: 's-own' } }, null)).toEqual({ text: '', told: null })
  }
  expect(checkNews({ ...checks([check()]), me: { name: 'ABC-100-planning', sessionId: 's-own' } }, []).text).toContain('test on 5630c9f: red')
  expect(checkNews(null, ['k'])).toEqual({ text: '', told: ['k'] })
})

const RUN = 'https://github.example/acme/acme-invoices/actions/runs/424049'
const merged = (deploy?: { state: string; run: string }) => withPr(BOARD, 152, { state: 'MERGED', base: 'main', ...(deploy ? { deploy } : {}) })
const DONE = 'PR #152 in acme-invoices (ABC-102: Display language from invoices.language) is merged into main, and its deploy run on main'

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

// The reader: what a PR carries from GitHub's answer, and the merged PR's deploy
test('reader: an open PR carries its head and checks; a PR with none carries neither', async () => {
  const b = await board({ facts: FAKE.with({ reviews: { '152': { head: HEAD } }, checks: { ...FAKE.f.checks, '152': [...FAKE.f.checks!['152']!, { name: 'test', bucket: 'fail', required: true, url: JOB }] } }) })
  const pr = sub(b, 'ABC-102').prs[0]!
  expect([pr.head, pr.checks!.at(-1)]).toEqual([HEAD, { name: 'test', bucket: 'fail', required: true, url: JOB, note: '' }])
  const bare = sub(await board(), 'ABC-103').prs
  expect(bare.every((p) => !('head' in p) && !('checks' in p) && !('deploy' in p))).toBe(true)
})

test('reader: a PR of the story merged in the last 3 days carries its deploy run, asked once for a repo and base; an older one is not asked', async () => {
  const day = (n: number) => new Date(1000000 - n * 24 * 3600 * 1000).toISOString()
  const prs = { ...FAKE.f.prs!, 'feature/ABC-101': { ...FAKE.f.prs!['feature/ABC-101']!, state: 'MERGED', mergedAt: day(1) },
    'feature/ABC-102': { ...FAKE.f.prs!['feature/ABC-102']!, state: 'MERGED', mergedAt: day(4) } }
  const ok = { status: 'completed', conclusion: 'success', workflowName: 'Pack / Deploy', createdAt: new Date(1000000 - 3600000).toISOString(), url: RUN }
  const asked: string[] = []
  const facts = FAKE.with({ prs, push_runs: { 'github.example/acme/acme-platform': [ok as never] } })
  const real = facts.pushRuns.bind(facts)
  facts.pushRuns = async (repo, branch) => (asked.push(repo + ' ' + branch), real(repo, branch))
  const b = await board({ facts })
  expect(sub(b, 'ABC-101').prs[0]!.deploy).toEqual({ state: 'deployed', run: RUN })
  expect(sub(b, 'ABC-102').prs[0]!.deploy).toBeUndefined()
  expect(asked).toEqual(['github.example/acme/acme-platform main'])
  const none = await board({ facts: FAKE.with({ prs, key_prs: null }) })                          // GitHub gives no answer: no deploy, not "merged" by mistake
  expect(sub(none, 'ABC-101').prs[0]!.deploy).toBeUndefined()
})

// The whole path: GitHub's answer in a read, the timer, the session's prompt
const SEEN = ['jira:ABC-102:0']                                                                   // the fixture's own Jira comment, told before
const RED = FIXTURE.with({ reviews: { ...FIXTURE.f.reviews, '152': { head: HEAD } },
  checks: { ...FIXTURE.f.checks, '152': [...FIXTURE.f.checks!['152']!, { name: 'test', bucket: 'fail', required: true, url: JOB }] } })
const GREEN = `${PAGE} 5630c9f stale-main green`                                                 // the job the fixture's PR 152 has, required and green
const TOLD = one(LEAD + `test on 5630c9f: red (${JOB})`)

test('a required check that turns red reaches Claude as the plugin\'s message once; a reload with the store tells nothing', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN], ['ci:s-own', [GREEN]]])
  const { calls, clock, world } = stubs(on, { store })
  const ui = await opened($)
  await clock.advance(2000)
  expect(calls.prompts).toEqual([])
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([TOLD])
  expect(store.get('ci:ABC-100:invoices')).toEqual([GREEN, `${PAGE} 5630c9f test red`])
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(calls.prompts).toEqual([TOLD])                                                          // once
})

test('a session started with the check already red and the store kept is told nothing', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: RED, store: new Map<string, unknown>([['comments:s-own', SEEN], ['ci:s-own', [GREEN, `${PAGE} 5630c9f test red`]]]) })
  await opened($)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([])
})

test('with no store the first read tells the red check and learns the green ones', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN]])
  const { calls, clock } = stubs(on, { fake: RED, store })
  await opened($)
  await settle(clock, () => calls.prompts.length > 0, 20000)
  await clock.advance(5000)
  expect(calls.prompts).toEqual([TOLD])
  expect(store.get('ci:ABC-100:invoices')).toEqual([GREEN, `${PAGE} 5630c9f test red`])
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
const MERGED_101 = { 'feature/ABC-101': { ...FIXTURE.f.prs!['feature/ABC-101']!, state: 'MERGED' } }

test('news built in a turn waits for its end, and a turn with no tool call still gets it', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  expect(calls.prompts).toEqual([])
  await turn.end()
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 5630c9f')
  expect(calls.prompts[0]).toContain('red')
})

test('two news of one turn come as one message', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.fake = FIXTURE.with({ ...RED.f, prs: { ...FIXTURE.f.prs!, ...MERGED_101 } })
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  await turn.end()
  await settle(clock, () => calls.prompts.length > 0)
  await clock.advance(2000)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 5630c9f')
  expect(calls.prompts[0]).toContain('is merged into')
})

test('a red then a green of one check on one head tells only the green', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  world.fake = FIXTURE.with({ ...RED.f, checks: { ...RED.f.checks, '152': [...FIXTURE.f.checks!['152']!, { name: 'test', bucket: 'pass', required: true, url: JOB }] } })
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
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  world.fake = FIXTURE.with({ reviews: { ...FIXTURE.f.reviews, '152': { head: HEAD2 } }, checks: FIXTURE.f.checks })
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  await turn.end()
  await clock.advance(5000)
  expect(calls.prompts.filter((p) => p.includes('5630c9f'))).toEqual([])
})

test('news told through PostToolBatch is not told again at idle', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  const got = await turn.batch()
  expect((got.additionalContext || []).join('\n')).toContain('test on 5630c9f')
  await turn.end()
  await clock.advance(3000)
  expect(calls.prompts).toEqual([])
})

test('a subagent\'s step and turn end get no news', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await clock.advance(3000)
  expect((await turn.batch('a1')).additionalContext).toBeUndefined()
  await turn.begin('sub1')
  await turn.end('a1', 'sub1')
  await clock.advance(3000)
  expect(calls.prompts).toEqual([])
  expect(((await turn.batch()).additionalContext || []).join('\n')).toContain('test on 5630c9f')
})

test('a comment and a CI line built in one turn come as one message', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: RED, store: new Map<string, unknown>() })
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
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 5630c9f')
})

test('news that comes while a background subagent still runs reaches the idle main session', async ($, on) => {
  const { calls, clock, world, turn, ui } = await inTurn($, on)
  await turn.end()
  await turn.begin('sub1')                                       // the subagent's turn.start does not say it is a subagent's
  await turn.step('sub1', 'a1')                                  // its first step does
  world.fake = RED
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts.length).toBe(1)
  expect(calls.prompts[0]).toContain('test on 5630c9f')
})
