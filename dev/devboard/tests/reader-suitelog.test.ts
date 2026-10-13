// The reader's suite log of a release, for the board's Suite log pane (the port of test_suitelog.py): each failed test
// with the last frame of its traceback and the error's first lines, each failed check, from the rerun when it ran
// tests and failed, else the full run; then the whole log, its first lines left out past a limit. Made-up logs only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { suiteLog } from '../hooks/reader/suitelog.ts'
import { fakeIo, TOOLS } from './world.ts'

const PATH = TOOLS + '/sessions/suite-abc1234.log'
const LINES = 4000                                    // the whole log's limit (suitelog.ts)

const FAILED = ['== tests', 'test_a (tests.test_x.A) ... FAIL', '', '='.repeat(70), 'FAIL: test_a (tests.test_x.A)', 'A docstring line.',
  '-'.repeat(70), 'Traceback (most recent call last):', '  File "tests/test_x.py", line 10, in test_a', '    self.helper()',
  '  File "tests/test_x.py", line 20, in helper', '    self.assertEqual(1, 2)', 'AssertionError: 1 != 2 : the two', 'differ here', '',
  '='.repeat(70), 'ERROR: test_b (tests.test_x.B)', '-'.repeat(70), 'Traceback (most recent call last):',
  '  File "tests/test_x.py", line 30, in test_b', '    open("x")', 'FileNotFoundError: no x', '', '-'.repeat(70), 'Ran 2 tests in 0.1s',
  '== syntax', 'bin/y.py:3: invalid syntax', 'FAIL a file does not parse', 'SOME CHECKS FAILED (Ran 2 tests)'].join('\n') + '\n'

// The suite log of v1.2.3 read from <files>: the full run at PATH, a rerun beside it when given
const read = (files: Record<string, string>, path = PATH) => suiteLog(fakeIo({ files }), 'v1.2.3', path)

test('each failure with its last frame and first error lines, and each failed check', async () => {
  const d = await read({ [PATH]: FAILED })
  expect(d.failed).toEqual([
    { name: 'test_x.A.test_a', lines: ['  File "tests/test_x.py", line 20, in helper', '    self.assertEqual(1, 2)',
      'AssertionError: 1 != 2 : the two', 'differ here'] },
    { name: 'test_x.B.test_b', lines: ['  File "tests/test_x.py", line 30, in test_b', '    open("x")', 'FileNotFoundError: no x'] },
    { name: 'check.syntax', lines: ['a file does not parse', 'bin/y.py:3'] }])
  expect([d.log[0], d.log.at(-1), d.cut, d.missing]).toEqual(['== tests', 'SOME CHECKS FAILED (Ran 2 tests)', 0, ''])
})

test('a rerun that ran tests and failed names what still fails, and follows the full log', async () => {
  const rerun = 'FAIL: test_a (tests.test_x.A)\n' + '-'.repeat(70) + '\nTraceback (most recent call last):\n' +
    '  File "t.py", line 1, in test_a\n    x()\nAssertionError: still\n' + '-'.repeat(70) + '\nRan 1 test in 0.1s\n\nFAILED (failures=1)\n'
  const d = await read({ [PATH]: FAILED, [PATH + '.rerun']: rerun })
  expect(d.failed.map((f) => f.name)).toEqual(['test_x.A.test_a'])
  const full = FAILED.split('\n').length - 1                                    // the full run's lines, then an empty one
  expect(d.log[full + 1]).toContain('── the rerun of the failed tests alone')
})

test("a rerun that ran nothing leaves the full run's failures", async () => {
  const d = await read({ [PATH]: FAILED, [PATH + '.rerun']: 'the tests could not be listed\nRan 0 tests in 0.000s\n\nFAILED (errors=1)\n' })
  expect(d.failed).toHaveLength(3)
})

test('a long log keeps its end and counts what was left out', async () => {
  const long = Array.from({ length: LINES + 25 }, (_, i) => `line ${i}\n`).join('')
  const d = await read({ [PATH]: long })
  expect([d.log.length, d.cut, d.log[0]]).toEqual([LINES, 25, 'line 25'])
})

test('no log says so', async () => {
  const d = await read({ [PATH]: FAILED }, TOOLS + '/sessions/gone.log')
  expect([d.failed, d.log]).toEqual([[], []])
  expect(d.missing).toStartWith('No suite log for v1.2.3')
})
