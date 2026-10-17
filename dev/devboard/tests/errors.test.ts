// The Errors card: PR Watch's error records the runner's triage took, folded and open, what became of each, × and
// Clear done (runner/errorwatch.py --clear-shown <ids>).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { afterWords } from '../hooks/components/Errors.tsx'
import { inFlow } from '../hooks/layout.ts'
import type { BoardData, ErrorRow } from '../hooks/model.ts'
import { endQuestion } from '../hooks/prompts.ts'
import { BACK_ROW, ERROR_ROWS, SHIPPING, WITH_BACK, WITH_ERRORS } from './fixtures.ts'
import { board, clickTitle, find, fits, has, labels, must, opened, runs, said, stubs, TOOLS } from './kit.tsx'

const row = (more: Partial<ErrorRow>): ErrorRow => ({ ...ERROR_ROWS[0]!, ...more })
const outcome = (kind: string, text = '') => ({ kind, text, title: kind === 'bug' || kind === 'already' ? text : null, at: '2026-10-06T21:14:00' })

test('errors: no record, no card; folded, one line with what was handled today and what is in progress', () => {
  expect(find(board(SHIPPING, 120), 'errors')).toBeUndefined()
  const folded = board(WITH_ERRORS, 120)
  expect(inFlow(must(folded, 'errors')).length).toBe(1)
  expect(said(must(folded, 'errors-h'))).toBe('▸ ERRORS  3 handled today · 2 in progress · newest: Background review of x #2: the session ended with no answer')   // ▸: a click on it opens it
  expect(labels(folded, 'errors-h')).toEqual([])
})

test('errors: open, newest first, each its time, severity and message, under it what the triage decided and where it is', () => {
  const open = board(WITH_ERRORS, 120, { errors: true })
  expect(said(must(open, 'errors-h'))).toBe('▾ ERRORS')                                    // no status open: the line under it counts
  expect(said(must(open, 'e-count'))).toBe('3 handled today · 2 in progress')
  expect(labels(open, 'errors-h')).toEqual(['Clear done'])
  expect([0, 1, 2, 3].map((i) => said(must(open, 'e-' + i)))).toEqual([
    '21:40  error  Background review of x #2: the session ended with no answer',
    '21:12  warning  Background review of x #1: a step was refused: git log',
    '20:58  warning  gh api: could not resolve host',
    '19:30  critical  The watcher did not reload'])
  expect([0, 1, 2, 3].map((i) => said(must(open, 'e-o-' + i)))).toEqual([
    '  → being looked at',
    '  → bug queued: Background reviews may run git log. · building',
    '  → network drop, nothing queued · done',
    '  → bug queued: A failed watcher reload is critical. · fixed in v1.88.1 · done'])
  expect([0, 1, 2, 3].map((i) => runs(must(open, 'e-' + i))[1]?.[1])).toEqual(['error', 'warning', 'warning', 'error'])
  expect([0, 1, 2, 3].map((i) => runs(must(open, 'e-o-' + i))[0]?.[1])).toEqual(['permission', 'permission', 'inactive', 'success'])
  expect([0, 1, 2, 3].map((i) => labels(open, 'e-' + i))).toEqual([[], [], ['×'], ['×']])   // × only on what is finished
  const busy = board({ ...WITH_ERRORS, errors: ERROR_ROWS.slice(0, 2) }, 120, { errors: true })
  expect(labels(busy, 'errors-h')).toEqual([])                                                  // nothing finished: no Clear done
})

test('errors: every status in words', () => {
  expect([
    row({ status: 'again in the next batch' }),
    row({ outcome: outcome('bug', 'A bug.'), status: 'queued' }),
    row({ outcome: outcome('bug', 'A bug.'), status: 'shipping' }),
    row({ outcome: outcome('bug', 'A bug.'), status: 'pushed' }),
    row({ outcome: outcome('bug', 'A bug.'), status: 'parked', done: true }),
    row({ outcome: outcome('bug', 'A bug.'), status: 'dropped', done: true }),
    row({ outcome: outcome('bug', 'A bug.'), status: 'fixed in v1.152.2', done: true, queuedAs: 'The bug, written again' }),
    row({ outcome: outcome('already', 'A bug.'), status: 'done', done: true }),
    row({ outcome: outcome('known', 'the nightly restart'), status: 'done', done: true }),
    row({ outcome: outcome('other', 'a one-off in a test repo'), status: 'done', done: true }),
    row({ outcome: outcome('gone', 'closed in PR Watch before the triage'), status: 'done', done: true }),
  ].map(afterWords)).toEqual([
    '→ again in the next batch',
    '→ bug queued: A bug. · queued',
    '→ bug queued: A bug. · shipping',
    '→ bug queued: A bug. · pushed',
    '→ bug queued: A bug. · parked · done',
    '→ bug queued: A bug. · dropped · done',
    '→ bug queued: The bug, written again · fixed in v1.152.2 · done',
    '→ already queued: A bug. · done',
    '→ known, nothing queued: the nightly restart · done',
    '→ a one-off in a test repo · done',
    '→ closed in PR Watch before the triage · done'])
  expect(endQuestion({ label: 'triage', pid: '9100', minutes: 1, lane: 'errors' }))
    .toBe("End the errors loop's triage session (pid 9100, 1 min in)? Its error records come again in the next batch.")
})

test('errors: one that came back after its fix shipped is said in red, and the heading counts those of the week', () => {
  const open = board(WITH_BACK, 120, { errors: true })
  expect(said(must(open, 'e-count'))).toBe('1 came back this week · 4 handled today · 3 in progress')
  expect(runs(must(open, 'e-count'))[0]?.[1]).toBe('error')
  expect(said(must(open, 'e-o-0'))).toBe('  → came back after v1.156.3: Background reviews still run git log. · queued')
  expect(runs(must(open, 'e-o-0'))[0]?.[1]).toBe('error')
  const fixed = { ...BACK_ROW, status: 'fixed in v1.160.0', done: true }
  expect(afterWords(fixed)).toBe('→ came back after v1.156.3: Background reviews still run git log. · fixed in v1.160.0 · done')
  expect(runs(must(board({ ...WITH_BACK, errors: [fixed] }, 120, { errors: true }), 'e-o-0'))[0]?.[1]).toBe('error')   // red still
  expect(said(must(board(WITH_ERRORS, 120), 'errors-h'))).toMatch(/^▸ ERRORS  3 handled today · 2 in progress/)      // none came back: no count
})

test('errors: every line fits, folded and open, 60 to 140 columns; a long title is cut, never where it is', () => {
  for (const cols of [60, 80, 110, 140]) for (const errors of [false, true]) fits(board(WITH_ERRORS, cols, { errors }), cols)
  for (const cols of [60, 80, 110, 140]) for (const errors of [false, true]) fits(board(WITH_BACK, cols, { errors }), cols)
  expect(said(must(board(WITH_ERRORS, 60, { errors: true }), 'e-o-3'))).toBe('  → bug queued: A failed watc… · fixed in v1.88.1 · done')
})

test('× clears that error and Clear done every finished one: gone at once, errorwatch.py told, then read again', async ($, on) => {
  const without = (ids: string[]): BoardData => ({ ...WITH_ERRORS, errors: ERROR_ROWS.filter((e) => !ids.includes(e.id)) })
  const { calls } = stubs(on, (c) => (c.runs.some((a) => a[2] === '--clear-shown' && a.includes('e1')) ? without(['e1', 'e2'])
    : c.runs.some((a) => a[2] === '--clear-shown') ? without(['e2']) : WITH_ERRORS))
  const ui = await opened($, 140)
  await clickTitle(ui, 'errors')
  await has(ui, '  → network drop, nothing queued · done')
  await ui.press({ key: 'e-x-2' })
  expect(await ui.find({ type: 'Text', text: /network drop/ })).toBeUndefined()
  await ui.press({ key: 'e-done' })
  expect(await ui.find({ type: 'Text', text: /fixed in v1\.88\.1/ })).toBeUndefined()
  await has(ui, '  → being looked at')
  expect(calls.runs.filter((a) => String(a[1]).endsWith('/errorwatch.py'))).toEqual([
    ['/usr/bin/python3', TOOLS + '/runner/errorwatch.py', '--clear-shown', 'e2'],
    ['/usr/bin/python3', TOOLS + '/runner/errorwatch.py', '--clear-shown', 'e1']])
})

test('a clear that fails says so', async ($, on) => {
  const { calls } = stubs(on, [WITH_ERRORS], { clear: 'Traceback: OSError' })
  const ui = await opened($, 140)
  await clickTitle(ui, 'errors')
  await ui.press({ key: 'e-x-2' })
  expect(calls.toasts).toContain('Could not clear the error: Traceback: OSError')
})
