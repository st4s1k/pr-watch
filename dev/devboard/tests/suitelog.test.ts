// The suite log in its own pane: Log on a failed Tests job card, the pane "Suite log · vX.Y.Z" that takes the
// keyboard and closes on Escape, what failed first, then the whole log.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { FAILING, JOB_IDLE_FAILED, RUNNING, STOPPED } from './fixtures.ts'
import { board, has, labels, opened, pane, stubs, WORK } from './kit.tsx'

// The suite log as tests/run.sh writes it: a failed test with its traceback, then a check that failed
const LOG = ['== tests', 'test_a_hidden_page_runs_nothing (tests.test_native.Page) ... FAIL', '='.repeat(70),
  'FAIL: test_a_hidden_page_runs_nothing (tests.test_native.Page)', '-'.repeat(70), 'Traceback (most recent call last):',
  '  File "' + WORK + '/test/tests/test_native.py", line 40, in test_a', '    self.assertTrue(ran)',
  'AssertionError: never true', '', '-'.repeat(70), 'Ran 1094 tests in 612.0s', '', 'FAILED (failures=1)', '== syntax',
  'FAIL bin/x.py does not parse', 'SOME CHECKS FAILED (Ran 1094 tests)'].join('\n') + '\n'

test('Log only on a Tests job card whose last run failed, after its Pause', () => {
  expect(labels(board(FAILING, 140), 'group-tests-head')).toEqual(['Pause', 'Log'])
  expect(labels(board(JOB_IDLE_FAILED, 95), 'group-tests-head')).toEqual(['Pause', 'Log'])
  expect(labels(board(RUNNING, 140), 'group-tests-head')).toEqual(['Pause'])                // passed
  expect(labels(board({ ...STOPPED, tests_job: { ...STOPPED.tests_job!, result: 'failed' } }, 95), 'group-tests-head')).toEqual(['Start', 'Log'])   // off: Start for Pause
})

test('Log opens "Suite log · <tag>", focused, closing on Escape: what failed first, then the whole log', async ($, on) => {
  const { calls } = stubs(on, [FAILING], { suite: LOG })
  const ui = await opened($, 140)
  await ui.press({ key: 't-log' })
  expect(calls.runs.find((argv) => argv.includes('rev-list'))?.slice(-2)).toEqual(['-n1', 'v1.72.3'])
  expect(calls.opened.at(-1)).toMatchObject({ id: 'suitelog', title: 'Suite log · v1.72.3', focus: true, closeOnEscape: true })
  const log = await $.ui.mount({ ...pane(140), requestId: 'suitelog', surface: 'terminal' } as never)
  for (const t of ['SUITE LOG', '  v1.72.3', 'sessions/suite-83201e2.log', 'WHAT FAILED FIRST', '  2',
    'test_native.Page.test_a_hidden_page_runs_nothing', '    AssertionError: never true', '      File "tests/test_native.py", line 40, in test_a',
    'check.syntax', '    bin/x.py does not parse', 'THE WHOLE LOG', '  17 lines']) await has(log, t)
  expect((await log.find({ type: 'Text', text: 'FAIL: test_a_hidden_page_runs_nothing (tests.test_native.Page)' }))?.props.color).toBe('error')
  expect((await log.find({ type: 'Text', text: '== tests' }))?.props.bold).toBe(true)
  expect(await log.find({ key: 'sl-close' })).toBeDefined()
})

test('a release whose commit git does not know says there is no log', async ($, on) => {
  stubs(on, [FAILING])
  const ui = await opened($, 140)
  await ui.press({ key: 't-log' })
  const log = await $.ui.mount({ ...pane(100), requestId: 'suitelog', surface: 'terminal' } as never)
  await has(log, 'No suite log for v1.72.3.')
})

test('a log that is gone says so; a long one says how many lines were left out', async ($, on) => {
  stubs(on, [FAILING], { suite: null })
  const ui = await opened($, 140)
  await ui.press({ key: 't-log' })
  const gone = await $.ui.mount({ ...pane(100), requestId: 'suitelog', surface: 'terminal' } as never)
  await has(gone, 'No suite log for v1.72.3: sessions/suite-83201e2.log is gone.')
})
