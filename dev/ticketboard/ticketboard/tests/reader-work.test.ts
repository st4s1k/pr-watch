// WORK.md files written before the skill's current shape, follow-up work, the Acceptance table, blockers; and one key
// with branches in several repos (read.py's tests until 0.20.0)
import { expect, test } from 'claude-code/testing'
import { acMentions, acNumbers } from '../hooks/reader/work.ts'
import { repoAlias, whereRepos } from '../hooks/reader/words.ts'
import DATA from './fixture/data.js'
import { board, edited, FAKE, facts, NEW_TICKET, sub, WORK } from './readkit.ts'
import type { FakeFacts } from './fakefacts.ts'

const data = () => structuredClone(DATA.facts)

test('the build order may sit under another heading; a started subtask puts planning behind it', async () => {
  const order = (await board({ facts: NEW_TICKET.edit(WORK, (t) => t.replace('## Build order', '## Subtasks (build order top to bottom)')), key: 'ABC-100' })).planning.steps[4]!
  expect([order.name, order.state]).toEqual(['Order', 'done'])
  const b = await board({ facts: edited(['## Build order', '## Order of work']) })
  expect([b.planning.done, b.next]).toEqual([true, 'Wait for CI on PR #152, then for its review (ABC-102)'])
})

test('an open follow-up PR is the live one', async () => {
  const f = data()
  f.prs!['feature/ABC-101'] = { ...f.prs!['feature/ABC-101']!, state: 'MERGED', mergedAt: '2026-10-05T14:00:00Z' }
  f.prs!['feature/ABC-101-fix'] = { number: 360, state: 'OPEN', baseRefName: 'main', headRefOid: 'aa', url: 'https://github.example/acme/acme-platform/pull/360', title: '' }
  f.refs!['acme-platform']!.push('feature/ABC-101-fix')
  const s = sub(await board({ facts: FAKE.with(f) }), 'ABC-101')
  expect([s.done, s.state, s.active, s.steps[5]!.fact, s.next]).toEqual([6, 'follow-ups · PR #360', true, '#353 merged 2026-10-05, follow-up #360 open', 'Get PR #360 reviewed'])
  expect(s.prs.map((p) => [p.number, p.state, p.follow, p.status])).toEqual([[353, 'MERGED', false, 'merged'], [360, 'OPEN', true, 'in review']])
})

test('every open follow-up PR shows; Hand over is the subtask\'s own PR', async () => {
  const f = data()
  f.prs!['feature/ABC-101'] = { ...f.prs!['feature/ABC-101']!, state: 'MERGED', mergedAt: '2026-10-05' }
  for (const [n, b] of [[362, 'feature/ABC-101-acca'], [369, 'feature/ABC-101-void']] as const) {
    f.prs![b] = { number: n, state: 'OPEN', baseRefName: 'main', headRefOid: String(n), url: 'u', title: '' }
    f.refs!['acme-platform']!.push(b)
  }
  f.checks = { '369': [{ name: 'build', bucket: 'pending' }], '362': [{ name: 'build', bucket: 'pass' }] }
  const s = sub(await board({ facts: FAKE.with(f) }), 'ABC-101')
  expect(s.state).toBe('follow-ups · PR #362, #369')
  // Hand over is the subtask's own PR: done, whatever the follow-ups' CI does; theirs is on their own lines
  expect([s.steps.map((x) => x.state), s.steps[4]!.fact, s.steps[5]!.fact, s.next]).toEqual([['done', 'done', 'done', 'done', 'done', 'done'],
    'PR #353 into main', '#353 merged 2026-10-05, follow-ups #362, #369 open', 'Wait for CI on PR #369, then for its review'])
  expect(s.prs.map((p) => [p.number, p.ci])).toEqual([[353, ''], [362, 'CI: 1 passed'], [369, 'CI: 1 running']])
})

test('a merged subtask still named in In progress is not active', async () => {
  const f = data()
  f.prs!['feature/ABC-101'] = { ...f.prs!['feature/ABC-101']!, state: 'MERGED' }
  expect(sub(await board({ facts: FAKE.with(f) }), 'ABC-101').active).toBe(false)
})

test('one item may cover several ACs; the ACs with no item follow the build-order line that covers them', async () => {
  expect(acNumbers('AC 1 raise, AC 2 cut (one element), AC 3 fields, AC 7 VOID leg')).toEqual([1, 2, 3, 7])
  expect(acNumbers('AC 2: same as AC 1, at g1')).toEqual([2])
  const a = (await board({ facts: edited(['- [ ] AC 2: first issue', '- [x] AC 2 and AC 3 first issue']) })).acceptance
  expect([a.met, a.groups[0]!.acs]).toEqual([2, 'AC 2–3'])
  expect(acMentions('3. ABC-103 — tests for AC 1–4, 7; AC 2+6 again; ACs 8 and 9')).toEqual([1, 2, 3, 4, 6, 7, 8, 9])
  const noItems = FAKE.edit(WORK, (t) => t.split('\n').filter((l) => !l.startsWith('- [ ] AC ')).join('\n')
    .replace('3. **ABC-103** last: tests on the ACs;', '3. **ABC-103** last: tests for AC 1–6;'))
  let acc = (await board({ facts: noItems })).acceptance
  expect([acc.met, acc.groups.map((g) => [g.acs, g.what])]).toEqual([0, [['AC 1–6', 'tests drafted in ABC-103']]])
  const prs = data().prs!
  prs['feature/ABC-103'] = { number: 153, state: 'OPEN', baseRefName: 'feature/ABC-102', headRefOid: 'x', title: '[ABC-103] Tests', url: 'https://github.example/acme/acme-invoices/pull/153' }
  acc = (await board({ facts: noItems.with({ prs }) })).acceptance
  expect(acc.groups.map((g) => [g.mark, g.acs, g.what])).toEqual([['◐', 'AC 1–6', 'in review in ABC-103 (#153)']])
  prs['feature/ABC-103'] = { ...prs['feature/ABC-103']!, state: 'MERGED' }
  acc = (await board({ facts: noItems.with({ prs }) })).acceptance
  expect([acc.met, acc.groups[0]!.what]).toEqual([6, 'met in ABC-103'])
})

const TABLE = `## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | \`RevisionSchemaTest#declaresOptionalRevision\` | ABC-103 |
| 2 | first issue carries 0 | \`InvoiceIssuedIT#firstIssueCarriesZero\` | ABC-102 |
| 3 | correction republishes with 1 | \`InvoiceIssuedIT#correctionCarriesOne\`, \`IssuedInvoiceTest#keepsRevision\` | ABC-102 |
| 4 | replay publishes nothing | — | ABC-103 |
| 5 | sequence is the version | \`InvoiceIssuedIT#sequenceIsVersion\` | ABC-102 |
| 6 | unsettle consumes a revision | ignored: Phase 2 | — |

## Decisions`
const TESTS = ['RevisionSchemaTest#declaresOptionalRevision', 'InvoiceIssuedIT#firstIssueCarriesZero', 'InvoiceIssuedIT#correctionCarriesOne', 'IssuedInvoiceTest#keepsRevision']
const acc = async (f: FakeFacts, more: object = {}) => {
  const a = (await board({ facts: f.with({ tests: TESTS, ...more }) })).acceptance
  return [a.met, a.total, a.groups.map((g) => [g.state, g.acs, g.what])] as const
}

test('the Acceptance table gives each AC its state', async () => {
  const story = edited(['## Decisions', TABLE])
  expect(await acc(story)).toEqual([0, 5, [['running', 'AC 2–3', 'in ABC-102 (#152), CI running'], ['missing', 'AC 5', 'test not found: InvoiceIssuedIT#sequenceIsVersion'],
    ['drafted', 'AC 1', 'tests drafted in ABC-103'], ['untested', 'AC 4', 'no test named yet (ABC-103)'], ['ignored', 'AC 6', 'ignored: Phase 2']]])
  expect((await acc(story, { runs: {} }))[2][0]).toEqual(['tested', 'AC 2–3', 'tested in ABC-102 (#152), CI passed'])
  const failed = { 'feature/ABC-102': [{ databaseId: 1, status: 'completed', conclusion: 'failure', workflowName: 'ci', headSha: '637f1c83', event: 'workflow_dispatch' }] }
  expect((await acc(story, { runs: failed }))[2][0]).toEqual(['failing', 'AC 2–3', 'CI failed in ABC-102 (#152)'])
  const prs = data().prs!
  prs['feature/ABC-102'] = { ...prs['feature/ABC-102']!, state: 'MERGED' }
  const [met, total, groups] = await acc(story, { prs })
  expect([met, total, groups[0]]).toEqual([2, 5, ['met', 'AC 2–3', 'met in ABC-102 (#152)']])
})

test('an NFR row is listed under the ACs', async () => {
  const story = edited(['## Decisions', `## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | \`RevisionSchemaTest#declaresOptionalRevision\` | ABC-103 |
| NFR latency | one sweep under a second | \`InvoiceIssuedIT#firstIssueCarriesZero\` | ABC-102 |

## Decisions`])
  const [, total, groups] = await acc(story)
  expect([total, groups]).toEqual([1, [['drafted', 'AC 1', 'tests drafted in ABC-103'], ['running', 'NFR latency', 'in ABC-102 (#152), CI running']]])
})

test('the blocker reason is the subtask\'s own; "see Blocker" becomes the blocker\'s plan', async () => {
  const overlap = NEW_TICKET.edit(WORK, (t) => t.replace('## Blocker: none for the code', '## Blocker / overlap\n\n- **ABC-103 overlaps PR #68 (ABC-102 helps).** More.'))
  let b = await board({ facts: overlap, key: 'ABC-100' })
  expect([sub(b, 'ABC-103').state, sub(b, 'ABC-102').group === 'blocked']).toEqual(['blocked · overlaps PR #68 (ABC-102 helps)', false])
  b = await board({ facts: overlap.edit(WORK, (t) => t.replace('### ABC-103 (invoices),', '### ABC-103 (blocked on #68) (invoices),')), key: 'ABC-100' })
  expect(sub(b, 'ABC-103').state).toBe('blocked · on #68')
  const plan = NEW_TICKET.edit(WORK, (t) => t.replace('## Blocker: none for the code', '## Blocker / overlap\n\n- **ABC-103 overlaps PR #68.** It adds the same rule.\n' +
    '  Plan: when #68 merges, check the rule; if #68 drops it, add it here.').replace('- [ ] AC 2: first issue', '- [ ] see Blocker\n- [ ] AC 2: first issue'))
  const s = sub(await board({ facts: plan, key: 'ABC-100' }), 'ABC-103')
  expect([s.next, s.blocker]).toEqual(['when #68 merges, check the rule',
    'ABC-103 overlaps PR #68. It adds the same rule. Plan: when #68 merges, check the rule; if #68 drops it, add it here.'])
})

test('a title loses any tag in brackets', async () => {
  expect(sub(await board({ facts: edited(['| ABC-102 | Publish', '| ABC-102 | [BE/Infra] Publish']) }), 'ABC-102').title).toBe('Publish revision from invoices.revision')
})

test('Where names the repos at its start; a repo\'s alias is what its name adds', () => {
  expect(whereRepos('pricing, platform')).toEqual(['pricing', 'platform'])
  expect(whereRepos('`invoices`, `platform` (schema part delegated)')).toEqual(['invoices', 'platform'])
  expect(whereRepos('platform #353, merged `50cb52ad`')).toEqual(['platform'])
  expect(whereRepos('platform repo, via `CHANNEL-INVOICES-PLATFORM.md`')).toEqual(['platform'])
  expect(whereRepos('')).toEqual([])
  expect(['acme-platform', 'acme-architecture', 'acme-pricing'].map((n) => repoAlias('acme-svc-billing', n))).toEqual(['platform', 'architecture', 'pricing'])
  expect(repoAlias('acme-invoices', 'tools')).toBe('tools')
})

// ABC-102 in two repos: Where says "invoices, platform", and its platform half has a Todo block of its own
async function twoRepos() {
  const f = edited(['| ABC-102 | Publish revision from invoices.revision | dev.one | invoices |', '| ABC-102 | Publish revision from invoices.revision | dev.one | invoices, platform |'],
    ['### ABC-103 (invoices)', '### ABC-102 (platform), branch `feature/ABC-102-schema` from `main`\n- [x] the schema half\n\n### ABC-103 (invoices)'])
  const platform = { 'feature/ABC-102-schema': { number: 360, state: 'OPEN', baseRefName: 'main', title: '[ABC-102] Schema half', url: 'https://github.example/acme/acme-platform/pull/360' },
    'feature/ABC-101': data().prs!['feature/ABC-101']! }
  const refs = { 'acme-invoices': ['feature/ABC-102', 'feature/ABC-99', 'feature/ABC-98', 'main'], 'acme-platform': ['feature/ABC-102-schema', 'feature/ABC-101', 'main'] }
  return board({ facts: f.with({ refs, repo_prs: { 'acme-platform': platform } }) })
}

test('several repos: a row per repo, each with its own branch, steps and PR; a tree in each repo', async () => {
  const b = await twoRepos()
  const [home, other] = b.subtasks.filter((s) => s.key === 'ABC-102')
  expect([home, other].map((s) => [s!.id, s!.part, s!.repo])).toEqual([['ABC-102', 'invoices', '/work/acme-invoices'], ['ABC-102@platform', 'platform', '/work/acme-platform']])
  expect([home!.state, other!.prs.map((p) => p.number), other!.steps[0]!.fact, other!.state, home!.current, other!.current])
    .toEqual(['CI running · PR #152', [360], 'feature/ABC-102-schema from main', 'in review · PR #360', true, false])
  expect([b.subtasks.length, b.bar.total, b.status.includes('102 platform in review')]).toEqual([4, 24, true])
  expect(b.stack.filter((c) => c.repo === 'acme-platform').flatMap((c) => c.nodes.map((n) => [n.branch, n.number, n.id]))).toContainEqual(['feature/ABC-102-schema', 360, 'ABC-102@platform'])
  expect(b.stack.filter((c) => c.repo === 'acme-invoices').flatMap((c) => c.nodes.filter((n) => n.key === 'ABC-102').map((n) => n.id))).toEqual(['ABC-102'])
})

test('several repos: the blocker and the notes stay on the home row; a word that is no repo is no row', async () => {
  const f = edited(['| invoices |\n| ABC-103', '| invoices, platform |\n| ABC-103'], ['## Blocker: none for the code', '## Blocker\n\n- ABC-102: waits for the platform release'])
  const s = (await board({ facts: f.with({ repo_prs: { 'acme-platform': {} } }) })).subtasks.filter((x) => x.key === 'ABC-102')
  expect([s.map((x) => x.id), s[1]!.blocker, s[1]!.steps[2]!.fact, s[1]!.steps[0]!.fact]).toEqual([['ABC-102', 'ABC-102@platform'], '', '', 'no branch yet'])
  const word = edited(['| invoices |\n| ABC-103', '| invoices, see notes |\n| ABC-103']).with({ siblings: ['acme-platform'] })
  expect((await board({ facts: word })).subtasks.map((x) => x.id)).toEqual(['ABC-101', 'ABC-102', 'ABC-103'])
})

test('several repos: a suffix-only branch is the subtask\'s; a wait names the repo; every repo with the key gets a row', async () => {
  const s = sub(await board({ facts: facts({ refs: { 'acme-invoices': ['feature/ABC-103-tests', 'feature/ABC-102', 'main'] } }) }), 'ABC-103')
  expect([s.has_branch, s.branch, s.steps[0]!.state]).toEqual([true, 'feature/ABC-103-tests', 'done'])
  expect(sub(await board({ facts: edited(['push only after #353 merges', 'push only after platform #353 merges']) }), 'ABC-103').waits).toBe('platform #353 to merge, then the 0.1.60 release')
  const refs = { 'acme-invoices': ['feature/ABC-102', 'main'], 'acme-platform': ['feature/ABC-101', 'main'], 'acme-billing': ['feature/ABC-103-fix', 'main'], 'acme-tools': ['main'] }
  const prs = { 'acme-billing': { 'feature/ABC-103-fix': { number: 7, state: 'OPEN', baseRefName: 'main', title: '[ABC-103] Fix', url: 'https://github.example/acme/acme-billing/pull/7' } } }
  const b = await board({ facts: facts({ refs, repo_prs: prs, siblings: ['acme-billing', 'acme-invoices', 'acme-platform', 'acme-tools'] }) })
  expect(b.subtasks.filter((x) => x.key === 'ABC-103').map((x) => [x.id, x.part, x.repo])).toEqual([['ABC-103', 'invoices', '/work/acme-invoices'],
    ['ABC-103@billing', 'billing', '/work/acme-billing']])
  const billing = b.subtasks.find((x) => x.id === 'ABC-103@billing')!
  expect([billing.branch, billing.state]).toEqual(['feature/ABC-103-fix', 'in review · PR #7'])
  expect(b.subtasks.filter((x) => x.key === 'ABC-101').map((x) => x.id)).toEqual(['ABC-101'])   // its Where names platform: read there already
})

// ticket-settle's section (skills-prw/ticket-settle): a fresh chat reads it, the board does not. Written with bullets,
// boxes, a table and a subtask key, the shapes the board does read elsewhere in the file.
test('a Hand-over section changes nothing on the board', async () => {
  const handOver = '\n## Hand-over ABC-7-acme-invoices\n\nCut off: ABC-101 pushed.\n\n- [ ] AC 1 still to check\n- **ABC-101**: waiting on review\n\n' +
    '| AC | What |\n|---|---|\n| 9 | not an acceptance row |\n\n### ABC-102 (not a todo block)\n- [ ] not a step\n'
  const plain = await board()
  const withIt = await board({ facts: FAKE.edit(WORK, (t) => t.trimEnd() + '\n' + handOver) })
  expect(withIt).toEqual(plain)
})
