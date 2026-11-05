// The reader on the fixture's story: which story, its subtasks' steps and states, the PRs and CI, the bar, the stack;
// and how a story is found (read.py's tests until 0.20.0)
import { expect, test } from 'claude-code/testing'
import { build } from '../hooks/reader/build.ts'
import { prInfo, NO_REVIEW } from '../hooks/reader/ci.ts'
import { probe } from '../hooks/reader/locate.ts'
import DATA from './fixture/data.js'
import { board, CWD, edited, FAKE, facts, NEW_TICKET, read, STORY, sub, TICKETS } from './readkit.ts'

const steps = (s: { steps: { state: string }[] }) => s.steps.map((x) => x.state)
const prs = () => structuredClone(DATA.facts.prs || {})

test('the story comes from the checked-out branch; planning collapses once WORK.md has its sections', async () => {
  const b = await board()
  expect([b.story.key, b.story.code, b.branch]).toEqual(['ABC-100', 'INV-7', 'feature/ABC-102'])
  expect(b.subtasks.map((s) => s.key)).toEqual(['ABC-101', 'ABC-102', 'ABC-103'])
  expect(b.planning.done).toBe(true)
})

test('a delegated subtask is read in its own repo', async () => {
  const s = sub(await board(), 'ABC-101')
  expect([s.repo, steps(s), s.state, s.tone]).toEqual(['/work/acme-platform', ['done', 'done', 'done', 'done', 'done', 'todo'], 'approved · PR #353', 'green'])
})

test('an open PR with CI running is handing over; with CI green, Hand over is done', async () => {
  const s = sub(await board(), 'ABC-102')
  expect(steps(s)).toEqual(['done', 'done', 'done', 'done', 'now', 'todo'])
  expect([s.steps[4]!.fact, s.steps[5]!.fact, s.state, s.tone]).toEqual(['PR #152 into feature/ABC-99 · CI running', 'after #150 merges', 'CI running · PR #152', 'blue'])
  const green = sub(await board({ facts: facts({ runs: {} }) }), 'ABC-102')
  expect([green.steps[4]!.state, green.state, green.steps[4]!.fact]).toEqual(['done', 'in review · PR #152', 'PR #152 into feature/ABC-99 · CI passed'])
  // a check that is not required failed: noted, not a CI failure
  expect([green.prs[0]!.ci, green.prs[0]!.ci_optional]).toEqual(['CI: 1 passed · 1 optional check failed', 1])
})

test('an active subtask says what is true: no branch, drafted, ready for PR; never "branching" or "handing over"', async () => {
  const free: [string, string][] = [['- push only after #353 merges (`0.4.20` not released before that)\n', ''],
    ['- [ ] bump `letters.version` 0.4.18 → 0.4.20 once released\n', ''], ['## In progress\n', '## In progress\n\n- **ABC-103**: started.\n']]
  const drafted = sub(await board({ facts: edited(...free) }), 'ABC-103')
  const bare = sub(await board({ facts: edited(...free, ['**Drafted: `draft-ABC-103/ABC-103.patch`** (+ README), applies on staged ABC-102.\n', '']) }), 'ABC-103')
  expect([drafted.state, drafted.tone, bare.state, bare.tone]).toEqual(['drafted', 'blue', 'no branch', 'blue'])
  const p = prs()
  delete p['feature/ABC-102']                                 // all ticked, no PR yet
  const ready = edited(['- [ ] full reactor green → code-style', '- [x] full reactor green → code-style']).with({ prs: p })
  expect(sub(await board({ facts: ready }), 'ABC-102').state).toBe('ready for PR')
})

test('failed CI, and a merged PR', async () => {
  const failed = { 'feature/ABC-102': [{ databaseId: 1, status: 'completed', conclusion: 'failure', workflowName: 'pack-deploy', headSha: '3a85a208', event: 'workflow_dispatch' }] }
  const s = sub(await board({ facts: facts({ runs: failed }) }), 'ABC-102')
  expect([s.steps[4]!.state, s.state, s.tone]).toEqual(['failed', 'CI failed · PR #152', 'red'])
  const p = prs()
  p['feature/ABC-101'] = { ...p['feature/ABC-101']!, state: 'MERGED', mergedAt: '2026-10-05T14:00:00Z' }
  const m = sub(await board({ facts: facts({ prs: p }) }), 'ABC-101')
  expect([m.done, m.state]).toEqual([6, 'merged · PR #353'])
})

test('checks a newer push cancelled are not a failure; a required check that failed is', async () => {
  const cancelled = { '152': [{ name: 'build', bucket: 'cancel' }, { name: 'build', bucket: 'pending' }] }
  expect(sub(await board({ facts: facts({ checks: cancelled, runs: {} }) }), 'ABC-102').state).toBe('CI running · PR #152')
  const required = { '152': [{ name: 'test', bucket: 'fail', required: true }, { name: 'scan', bucket: 'pass' }] }
  const s = sub(await board({ facts: facts({ checks: required, runs: {} }) }), 'ABC-102')
  expect([s.state, s.next]).toEqual(['CI failed · PR #152', 'Fix CI on PR #152 (test)'])
})

test('comments, change requests and approvals', async () => {
  const withReviews = async (reviews: Record<string, object>) => {
    const b = await board({ facts: facts({ runs: {}, reviews: { '353': { decision: 'APPROVED', approvals: 1 }, ...reviews } }) })
    return [b, sub(b, 'ABC-102')] as const
  }
  let [b, s] = await withReviews({ '152': { comments: 2, threads: 3 } })
  expect([s.state, s.tone, s.group, s.next]).toEqual(['2 comments · PR #152', 'red', 'needs you', 'Answer 2 comments on PR #152'])
  expect(b.attention).toEqual([{ number: 152, url: 'https://github.example/acme/acme-invoices/pull/152', status: '2 comments', key: 'ABC-102' }])
  expect(b.approved.map((p) => p.number)).toEqual([353])
  ;[b, s] = await withReviews({ '152': { changes: 1, comments: 2 } })
  expect([s.state, s.next]).toEqual(['changes asked · PR #152', 'Make the changes asked for on PR #152'])
  ;[b, s] = await withReviews({ '152': { decision: 'APPROVED', approvals: 2 } })
  expect([s.state, s.tone, s.next]).toEqual(['approved · PR #152', 'green', 'Merge PR #152'])
})

test('GitHub\'s GraphQL answer as plain facts', () => {
  const raw = { data: { repository: { pullRequest: {
    author: { login: 'dev-one' }, reviewDecision: 'CHANGES_REQUESTED',
    latestOpinionatedReviews: { nodes: [{ state: 'APPROVED', author: { login: 'rev-a' } }, { state: 'CHANGES_REQUESTED', author: { login: 'rev-b' } }] },
    reviewThreads: { nodes: [{ isResolved: false, comments: { nodes: [{ author: { login: 'rev-b' } }] } },
      { isResolved: false, comments: { nodes: [{ author: { login: 'dev-one' } }] } }, { isResolved: true, comments: { nodes: [{ author: { login: 'rev-a' } }] } }] },
    commits: { nodes: [{ commit: { statusCheckRollup: { contexts: { nodes: [
      { __typename: 'CheckRun', name: 'test', status: 'COMPLETED', conclusion: 'FAILURE', isRequired: true },
      { __typename: 'CheckRun', name: 'scan', status: 'IN_PROGRESS', conclusion: null, isRequired: false },
      { __typename: 'CheckRun', name: 'old', status: 'COMPLETED', conclusion: 'CANCELLED', isRequired: false },
      { __typename: 'StatusContext', context: 'stale-main', state: 'SUCCESS', isRequired: true }] } } } }] },
  } } } }
  const info = prInfo(raw)
  expect(info.checks.map(({ name, bucket, required }) => ({ name, bucket, required }))).toEqual([{ name: 'test', bucket: 'fail', required: true }, { name: 'scan', bucket: 'pending', required: false },
    { name: 'old', bucket: 'cancel', required: false }, { name: 'stale-main', bucket: 'pass', required: true }])
  expect([info.decision, info.approvals, info.changes, info.threads, info.comments]).toEqual(['CHANGES_REQUESTED', 1, 1, 2, 1])
  expect(prInfo({ errors: ['no'] })).toEqual(NO_REVIEW)
})

test('a drafted subtask without a branch waits; active is the checked-out branch and In progress', async () => {
  const b = await board()
  const s = sub(b, 'ABC-103')
  expect([steps(s), s.steps[0]!.fact, s.state, s.waits, s.tone]).toEqual([['todo', 'done', 'done', 'todo', 'todo', 'todo'],
    'no branch yet, draft in draft-ABC-103/', 'drafted · waits for #353', '#353 to merge, then the 0.4.20 release', 'amber'])
  expect(b.subtasks.filter((x) => x.active).map((x) => x.key)).toEqual(['ABC-101', 'ABC-102'])
  expect(b.subtasks.filter((x) => x.current).map((x) => x.key)).toEqual(['ABC-102'])
})

test('blocked only when the blocker section names it', async () => {
  expect((await board()).subtasks.some((s) => s.group === 'blocked')).toBe(false)
  const s = sub(await board({ facts: edited(['## Blocker: none for the code', '## Blocker: ABC-103 needs the 0.4.20 release']) }), 'ABC-103')
  expect([s.group, s.state]).toEqual(['blocked', 'blocked · ABC-103 needs the 0.4.20 release'])
})

test('acceptance grouped; the bar, legend, next, waits and status line; the buttons and PRs', async () => {
  const b = await board()
  expect([b.acceptance.met, b.acceptance.total]).toEqual([0, 6])
  expect(b.acceptance.groups.map((g) => [g.mark, g.acs, g.what, g.need])).toEqual([['◐', 'AC 2–6', 'tests drafted in ABC-103', ''],
    ['○', 'AC 1', 'InvoiceMailed letter carries an optional footer', 'needs 0.4.20']])
  expect(b.bar).toEqual({ done: 11, now: 1, total: 18, segments: [{ tone: 'green', steps: 5 }, { tone: 'blue', steps: 4 }, { tone: 'amber', steps: 2 }] })
  expect(b.legend.map((l) => [l.label, l.count])).toEqual([['running', 1], ['waiting', 1], ['approved', 1]])
  expect([b.next, b.waits, b.status]).toEqual(['Wait for CI on PR #152, then for its review (ABC-102)', 'ABC-103 waits for #353 to merge, then the 0.4.20 release',
    'ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353'])
  expect(b.buttons.work.endsWith('ABC-100/WORK.md')).toBe(true)
  expect(sub(b, 'ABC-102').prs.map((p) => [p.number, p.state, p.follow, p.title])).toEqual([[152, 'OPEN', false, 'Display language from invoices.language']])
  expect(sub(b, 'ABC-103').prs).toEqual([])
})

test('every open branch from its repo\'s default branch up; two stacks in one repo, the default branch by its real name', async () => {
  expect((await board()).stack.map((c) => [c.repo, c.base, c.nodes.map((n) => [n.number, n.key, n.mine])])).toEqual([
    ['acme-platform', 'main', [[353, 'ABC-101', true]]],                     // on main alone: a chain of one
    ['acme-invoices', 'main', [[149, 'ABC-98', false], [150, 'ABC-99', false], [152, 'ABC-102', true]]]])
  const p = prs()
  p['feature/ABC-103'] = { number: 153, state: 'OPEN', baseRefName: 'develop', headRefOid: 'x', title: '[ABC-103] Tests', url: 'https://github.example/acme/acme-invoices/pull/153' }
  p['feature/ABC-98'] = { ...p['feature/ABC-98']!, baseRefName: 'develop' }
  const b = await board({ facts: facts({ prs: p, default_branch: { 'acme-invoices': 'develop' } }) })
  expect(b.stack.filter((c) => c.repo === 'acme-invoices').map((c) => [c.base, c.nodes.map((n) => n.number)])).toEqual([['develop', [149, 150, 152]], ['develop', [153]]])
})

test('probe: a service repo, a repo with no folder under the tickets folder (away), and a folder outside git', async () => {
  expect(await probe(FAKE, CWD, TICKETS)).toEqual({ service: 'acme-invoices', key: 'ABC-102', branch: 'feature/ABC-102', away: false })
  expect(await probe(FAKE, '/work/tools', TICKETS)).toEqual({ service: 'tools', key: null, away: true })
  expect(await probe(Object.assign(FAKE.with(), { root: async () => null }), '/tmp', TICKETS)).toEqual({ service: null, key: null, away: false })
})

test('a key finds its story from a subtask or the story; on main the newest branch with a story is used', async () => {
  expect((await board({ key: 'ABC-103' })).story.key).toBe('ABC-100')
  expect((await board({ key: 'ABC-100' })).story.key).toBe('ABC-100')
  expect((await read({ key: 'ABC-999' })).ok).toBe(false)
  const b = await board({ facts: facts({ head: 'main' }) })
  expect([b.story.key, b.subtasks.some((s) => s.current)]).toEqual(['ABC-100', false])
})

test('a pick holds whatever branch the folder is on', async () => {
  // two sessions share one folder: the other one's checkout must not undo this one's pick
  for (const head of ['feature/ABC-102', 'feature/ABC-111', 'main']) {
    const b = await board({ key: 'ABC-110', facts: facts({ head }) })
    expect([b.story.key, b.pinned]).toEqual(['ABC-110', true])
  }
})

test('nested folders are found; before WORK.md the board shows planning', async () => {
  const nested = Object.fromEntries(Object.entries(FAKE.fs).filter(([p]) => p.startsWith(STORY + '/'))
    .map(([p, t]) => [p.replace(STORY, TICKETS + '/acme-invoices/ABC-90/ABC-100'), t]))
  const moved = FAKE.with({}, { ...Object.fromEntries(Object.keys(FAKE.fs).filter((p) => p.startsWith(STORY + '/')).map((p) => [p, null])), ...nested })
  expect((await board({ key: 'ABC-102', facts: moved })).story.key).toBe('ABC-100')
  const fresh = NEW_TICKET.with({}, { [STORY + '/WORK.md']: null, [STORY + '/BRIEFING.md']: null })
  const b = await board({ key: 'ABC-100', facts: fresh })
  expect([b.planning.done, b.planning.steps.map((s) => s.state), b.story.title, b.next]).toEqual([false, ['done', 'todo', 'todo', 'todo', 'todo', 'todo'],
    'InvoiceMailed Shows the Language It Is Sent In', 'Check the architecture'])                    // the brief is only for a ticket not obvious
  expect(b.subtasks.map((s) => s.title)).toEqual(['Letter preview and optional language in InvoiceMailed', 'Display language from invoices.language',
    'Tests: language fallback and odd alphabets'])
})

test('a planning step a session was seen doing is done before WORK.md says so; a brief not written is then skipped', async () => {
  const fresh = NEW_TICKET.with({}, { [STORY + '/WORK.md']: null, [STORY + '/BRIEFING.md']: null })
  const seen = (planned: Record<string, string[]>) => build(fresh, { cwd: CWD, key: 'ABC-100', tickets: TICKETS, state: '', jiraSeen: null, planned })
  const b = await seen({ 'ABC-100': ['Architecture'], 'ABC-110': ['Brief'] })
  if (!b.ok) throw new Error(b.why)
  expect([b.planning.steps.map((s) => [s.name, s.state, s.fact]).slice(1, 4), b.next]).toEqual([[['Brief', 'done', 'skipped'],
    ['Architecture', 'done', 'checked'], ['Survey', 'todo', '']], 'Survey the repo'])
  const briefing = await seen({ 'ABC-100': ['Brief'] })                 // the briefing skill loaded, BRIEFING.md not written yet
  if (!briefing.ok) throw new Error(briefing.why)
  expect([briefing.planning.steps[1]!.fact, briefing.next]).toEqual(['briefing', 'Check the architecture'])
})
