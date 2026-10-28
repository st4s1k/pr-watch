// The flow watch's fourth signal, Truth (runner/ts/flowtruth.ts, flowlook.ts): a kept PR or ticket step that GitHub or
// Jira contradicts, on made-up app files (flowkit.mjs): told once and queued once as a bug, on the second look; a file
// over 10 min old is unknown, and an unknown side never closes or tells a signal.
// Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/flowtruth.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { DEV, tablesOf } from '../flow.ts'
import { flowLook } from '../flowlook.ts'
import { appFiles, flowWorld, OPEN_108, TABLES, TRUTH_TABLES } from './flowkit.mjs'

// The truth signal: the world's app files as <what> says, looked at <n> times 10 min apart (the files read again each time)
function truthLooks(what, n = 2, extra = {}) {
  const w = flowWorld({ tables: TRUTH_TABLES, files: appFiles(what), ...extra })
  for (let i = 0; i < n; i++) {
    if (i) {
      w.later(10)
      w.appFiles = appFiles(what, w.clock)
    }
    flowLook(w)
  }
  return w
}
const MERGED_IN_REVIEW = { prs: 'In review', merged: true }
const MERGED_TITLE = 'shop#108: the app says In review, GitHub says merged.'

test('a merged PR kept In review gives the truth signal', () => {
  const w = truthLooks(MERGED_IN_REVIEW)
  assert.deepEqual(w.told, [{ name: DEV, text: 'Flow: shop#108: the app says In review, GitHub says merged' }])
  assert.deepEqual(w.bugs.map((b) => [b.name, b.title]), [['flow-truth-pr-shop-108', MERGED_TITLE]])
  assert.match(w.bugs[0].text, /^\*\*shop#108: the app says In review, GitHub says merged\.\*\* \*\(S · bug\)\* Found by the flow watch on /)
  assert.deepEqual(w.saved().signals.map((s) => [s.kind, s.said]), [['truth', true]])
})

test('an open PR kept In review gives none', () => {
  const w = truthLooks({ prs: 'In review', mine: [OPEN_108] }, 3)
  assert.deepEqual([w.told, w.bugs, w.saved().signals], [[], [], []])
})

test('an open PR that conflicts or fails is told where the state does not allow it', () => {
  const w = truthLooks({ prs: 'Waits for GitHub', mine: [{ ...OPEN_108, mergeable: 'CONFLICTING', ci: { state: 'red' } }] })
  assert.equal(w.told[0].text, 'Flow: shop#108: the app says Waits for GitHub, GitHub says conflicts with main and a check failing')
  assert.equal(truthLooks({ prs: 'In review', mine: [{ ...OPEN_108, mergeable: 'CONFLICTING' }] }).told.length, 0)
})

test('a PR gone from GitHub\'s open list and not merged is "not open"', () => {
  assert.equal(truthLooks({ prs: 'In review' }).told[0].text, 'Flow: shop#108: the app says In review, GitHub says not open')
})

test('a Jira status the step does not allow gives it', () => {
  const w = truthLooks({ step: 'pr', row: { status: 'Closed', category: 'done' } })
  assert.deepEqual(w.told, [{ name: DEV, text: 'Flow: ABC-101: the app says PR open, Jira says Closed' }])
  assert.deepEqual(w.bugs.map((b) => b.title), ['ABC-101: the app says PR open, Jira says Closed.'])
  assert.equal(truthLooks({ step: 'pr', row: { status: 'In Progress', category: 'indeterminate' } }, 3).told.length, 0)
  assert.equal(truthLooks({ step: 'read', row: { status: 'Closed', category: 'done' } }).told.length, 0)   // no row for it: not checked
  assert.equal(truthLooks({ step: 'pr' }, 3).told.length, 0)                      // no Jira row: unknown
})

test('the same disagreement on three looks is told once and queued once', () => {
  const w = truthLooks(MERGED_IN_REVIEW, 4)
  assert.equal(w.told.length, 1)
  assert.equal(w.bugs.length, 1)
})

test('a title queued already is told, not queued again', () => {
  const again = flowWorld({ tables: TRUTH_TABLES, files: appFiles(MERGED_IN_REVIEW) })
  again.queueText = `**${MERGED_TITLE.replace('says In', 'says\n  In')}** *(S · bug)* Found by the flow watch`   // wrapped
  flowLook(again)
  again.later(10)
  again.appFiles = appFiles(MERGED_IN_REVIEW, again.clock)
  flowLook(again)
  assert.equal(again.told.length, 1)
  assert.deepEqual(again.bugs, [])
})

test('a bug item the queue refuses is said, and the signal stays told', () => {
  const w = flowWorld({ tables: TRUTH_TABLES, files: appFiles(MERGED_IN_REVIEW) })
  w.queueBug = () => ({ ok: false, said: 'no inbox' })
  flowLook(w)
  w.later(10)
  w.appFiles = appFiles(MERGED_IN_REVIEW, w.clock)
  flowLook(w)
  assert.deepEqual(w.said, ['watchdog: flow: not queued (no inbox)'])
  assert.equal(w.saved().signals[0].said, true)
})

test('the first look that sees it tells nothing', () => {
  const w = truthLooks(MERGED_IN_REVIEW, 1)
  assert.deepEqual([w.told, w.bugs], [[], []])
  assert.deepEqual(w.saved().signals.map((s) => [s.kind, s.said]), [['truth', false]])
})

test('a disagreement that clears before the second look is never told', () => {
  const w = truthLooks(MERGED_IN_REVIEW, 1)
  w.later(10)
  w.appFiles = appFiles({ prs: 'Merged', merged: true }, w.clock)
  flowLook(w)
  assert.deepEqual([w.told, w.bugs, w.saved().signals], [[], [], []])
})

test('records over 10 min old give none', () => {
  assert.equal(truthLooks({ ...MERGED_IN_REVIEW, age: 11 }, 3).told.length, 0)
  assert.equal(truthLooks({ step: 'pr', row: { status: 'Closed', category: 'done' }, age: 11 }, 3).told.length, 0)
  const w = truthLooks(MERGED_IN_REVIEW, 3)
  assert.equal(w.told.length, 1)
})

test('tables with no truth column, bad files and a repo that failed give none', () => {
  assert.equal(truthLooks(MERGED_IN_REVIEW, 3, { tables: TABLES }).told.length, 0)
  const w = flowWorld({ tables: TRUTH_TABLES, files: { 'dashboard-cards.json': '{', 'myprs/states.json': 'x', 'tickets/read.json': '[]' } })
  flowLook(w)
  assert.deepEqual(w.saved().signals, [])
  const cards = JSON.parse(appFiles(MERGED_IN_REVIEW)['dashboard-cards.json'])
  cards.repos.shop.error = 'rate limit'
  assert.equal(truthLooks({ ...MERGED_IN_REVIEW }, 1, { files: { ...appFiles(MERGED_IN_REVIEW), 'dashboard-cards.json': JSON.stringify(cards) } })
    .saved().signals.length, 0)
})

test('tablesOf reads the truth column, only arrays of strings', () => {
  const got = tablesOf(JSON.stringify({ tables: [{ name: 'pr', truth: { Merged: ['merged', 3, 'gone'], Closed: 'x' } }] })).tables[0]
  assert.deepEqual(got.truth, { Merged: ['merged', 'gone'] })
  assert.deepEqual(tablesOf(TABLES).tables[0].truth, {})
})

test('a repo the cards do not have is unknown: no signal', () => {
  const files = appFiles(MERGED_IN_REVIEW)
  files['myprs/states.json'] = JSON.stringify({ pr: { 'other#9': { state: 'In review', at: '2026-10-20T10:00:00Z' } } })
  const w = flowWorld({ tables: TRUTH_TABLES, files })
  flowLook(w)
  w.later(10)
  w.appFiles = { ...files, 'dashboard-cards.json': appFiles(MERGED_IN_REVIEW, w.clock)['dashboard-cards.json'] }
  flowLook(w)
  assert.deepEqual([w.told, w.saved().signals], [[], []])
})

test('a states command that fails on the second look tells and queues nothing', () => {
  const w = truthLooks(MERGED_IN_REVIEW, 1)
  w.later(10)
  w.appFiles = appFiles(MERGED_IN_REVIEW, w.clock)
  w.tablesText = null
  flowLook(w)
  assert.deepEqual([w.told, w.bugs], [[], []])
  w.later(10)
  w.appFiles = appFiles(MERGED_IN_REVIEW, w.clock)
  w.tablesText = TRUTH_TABLES
  flowLook(w)
  assert.equal(w.told.length, 1)
})

test('an old file does not close a told signal: it is not told again when the file is fresh', () => {
  const w = truthLooks(MERGED_IN_REVIEW, 2)
  assert.equal(w.told.length, 1)
  w.later(10)
  w.appFiles = appFiles({ ...MERGED_IN_REVIEW, age: 30 }, w.clock)
  flowLook(w)
  assert.deepEqual(w.saved().signals.map((s) => [s.kind, s.said]), [['truth', true]])
  w.later(10)
  w.appFiles = appFiles(MERGED_IN_REVIEW, w.clock)
  flowLook(w)
  assert.deepEqual([w.told.length, w.bugs.length], [1, 1])
})

test('a key the app no longer keeps closes its signal', () => {
  const w = truthLooks(MERGED_IN_REVIEW, 2)
  w.later(10)
  w.appFiles = appFiles({ merged: true }, w.clock)
  flowLook(w)
  assert.deepEqual(w.saved().signals, [])
})
