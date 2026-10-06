// The suite log in its own pane: Log on a failed Tests job card, the pane "Suite log · vX.Y.Z" that takes the
// keyboard and closes on Escape, what failed first, then the whole log.
import { expect, test } from 'claude-code/testing'
import type { SuiteLog } from '../hooks/model.ts'
import { FAILING, JOB_IDLE_FAILED, RUNNING, STOPPED } from './fixtures.ts'
import { board, has, labels, opened, pane, stubs, TOOLS } from './kit.tsx'

const LOG: SuiteLog = {
  tag: 'v1.72.3', path: 'sessions/suite-83201e2.log', cut: 0, missing: '',
  failed: [{ name: 'test_native.Page.test_a_hidden_page_runs_nothing', lines: ['  File "tests/test_native.py", line 40, in test_a',
    '    self.assertTrue(ran)', 'AssertionError: never true'] }, { name: 'check.syntax', lines: ['bin/x.py does not parse'] }],
  log: ['== tests', 'test_a (tests.test_native.Page) ... FAIL', 'FAIL: test_a (tests.test_native.Page)', 'ok   every file parses',
    'SOME CHECKS FAILED (Ran 1094 tests)'],
}

test('Log only on a Tests job card whose last run failed', () => {
  expect(labels(board(FAILING, 140), 't-h')).toEqual(['Log'])
  expect(labels(board(JOB_IDLE_FAILED, 95), 't-h')).toEqual(['Log'])
  expect(labels(board(RUNNING, 140), 't-h')).toEqual([])                       // passed
  expect(labels(board({ ...STOPPED, tests_job: { ...STOPPED.tests_job!, result: 'failed' } }, 95), 't-h')).toEqual(['Log'])   // off
})

test('Log opens "Suite log · <tag>", focused, closing on Escape: what failed first, then the whole log', async ($, on) => {
  const { calls } = stubs(on, [FAILING], { suite: LOG })
  const ui = await opened($, 140)
  await ui.press({ key: 't-log' })
  expect(calls.runs).toContainEqual(['/usr/bin/python3', TOOLS + '/board/suitelog.py', 'v1.72.3'])
  expect(calls.opened.at(-1)).toMatchObject({ id: 'suitelog', title: 'Suite log · v1.72.3', focus: true, closeOnEscape: true })
  const log = await $.ui.mount({ ...pane(140), requestId: 'suitelog', surface: 'terminal' } as never)
  for (const t of ['SUITE LOG', '  v1.72.3', 'sessions/suite-83201e2.log', 'WHAT FAILED FIRST', '  2',
    'test_native.Page.test_a_hidden_page_runs_nothing', '    AssertionError: never true', 'check.syntax', '    bin/x.py does not parse',
    'THE WHOLE LOG', '  5 lines']) await has(log, t)
  expect((await log.find({ type: 'Text', text: 'FAIL: test_a (tests.test_native.Page)' }))?.props.color).toBe('error')
  expect((await log.find({ type: 'Text', text: '== tests' }))?.props.bold).toBe(true)
  expect(await log.find({ key: 'sl-close' })).toBeDefined()
})

test('a log that cannot be read says why in the pane', async ($, on) => {
  stubs(on, [FAILING])
  const ui = await opened($, 140)
  await ui.press({ key: 't-log' })
  const log = await $.ui.mount({ ...pane(100), requestId: 'suitelog', surface: 'terminal' } as never)
  await has(log, 'Could not read the suite log: no log')
})

test('a log that is gone says so; a long one says how many lines were left out', async ($, on) => {
  stubs(on, [FAILING], { suite: { ...LOG, failed: [], log: [], missing: 'No suite log for v1.72.3: sessions/suite-83201e2.log is gone.' } })
  const ui = await opened($, 140)
  await ui.press({ key: 't-log' })
  const gone = await $.ui.mount({ ...pane(100), requestId: 'suitelog', surface: 'terminal' } as never)
  await has(gone, 'No suite log for v1.72.3: sessions/suite-83201e2.log is gone.')
})
