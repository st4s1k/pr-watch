// The tests job's suite (runner/ts/suite.ts) on a made-up world: passed with its minutes, a changed run's own tests (none:
// passed, nothing run), a run or a rerun the Mac slept through, a failed check, the failed tests rerun 4 at a time by
// name or by module, a rerun that passed (the flakes), one that ran nothing, one that failed too. The checkout before it:
// checkout.test.mjs. The bash side, node, git and a fake tests/run.sh: devboard/tests/test_testsjob.py. Run by node's
// own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { failedModules, JOBS, rerunOf, suite } from '../suite.ts'
import { WAITS } from './mackit.mjs'

const SHA = 'abc1234def5678'
const LOG = '/s/suite-abc1234.log'
const D = '-'.repeat(70)
const E = '='.repeat(70)
const PASSED = ['Ran 900 tests in 500s', 'OK', 'ALL CHECKS PASSED (Ran 900 tests)']
const failure = (kind, test, klass, error) => [E, `${kind}: ${test} (tests.${klass})`, D, 'Traceback (most recent call last):',
  '  File "x.py", line 1', error, '']
// A full run: test_a failed in test_x, its module named in "== failed: "
const FAILED = ['== tests', ...failure('FAIL', 'test_a', 'test_x.A', 'AssertionError: 1 != 2'), '== failed: test_x 3/40',
  'Ran 900 tests in 500s', 'SOME CHECKS FAILED (Ran 900 tests)']

// A made-up world: each run gives the next output given (none left: passed); what it said, ran, queued, flaky.log
function world({ runs = [], slept = [0, 0], minutes = 12 } = {}) {
  let clock = 1000
  const sleeps = [...slept]
  const w = {
    said: [], ran: [], added: [], flakyText: '',
    now: () => new Date(2026, 9, 7, 14, 41),
    queue: () => '',
    add: (item) => (w.added.push(item), { ok: true, said: 'bugs place 1 of 1' }),
    say: (line) => w.said.push(line),
    testsJob: () => {},
    flakyLog: () => w.flakyText,
    flaky: (line) => { w.flakyText += line },
    suiteLog: (sha) => `/s/suite-${sha.slice(0, 7)}.log`,
    run: (tests, jobs, log) => {
      w.ran.push(`run ${jobs} ${log} ${tests.join(' ')}`.trim())
      clock += minutes * 60
      return runs.shift() ?? PASSED
    },
    seconds: () => clock,
    slept: () => sleeps.shift() ?? 0,
  }
  return w
}

test('a suite that passes says its last line and its minutes', async () => {
  const w = world()
  assert.deepEqual(await suite(w, SHA), { end: 'passed', log: LOG, failed: [] })
  assert.deepEqual(w.ran, [`run 4 ${LOG}`])
  assert.deepEqual(w.said, ['  suite abc1234: ALL CHECKS PASSED (Ran 900 tests) · 12 min'])
})

test("a changed run names its own tests, under its own label; the full suite's estimate is not its", async () => {
  const w = world()
  const plan = { kind: 'changed', tests: ['errors.tests.test_plugin', 'test_architecture'], said: '' }
  assert.equal((await suite(w, SHA, plan)).end, 'passed')
  assert.deepEqual(w.ran, [`run 4 ${LOG} errors.tests.test_plugin test_architecture`])
  assert.deepEqual(w.said, ['  changed tests abc1234: ALL CHECKS PASSED (Ran 900 tests) · 12 min'])
  const failed = world({ runs: [FAILED] })
  await suite(failed, SHA, plan)
  assert.equal(failed.said[0], '  changed tests abc1234 (12 min): failed test_x - rerunning 1, 4 at a time · Ran 900 tests')
})

test('a changed run no test covers: passed, nothing run', async () => {
  const w = world()
  assert.deepEqual(await suite(w, SHA, { kind: 'changed', tests: [], said: '' }), { end: 'passed', log: LOG, failed: [] })
  assert.deepEqual([w.ran, w.said], [[], ['  changed tests abc1234: no test covers the changed files']])
})

test('a changed run the Mac slept through says its own label', async () => {
  const w = world({ runs: [FAILED], slept: [100, 161] })
  assert.equal((await suite(w, SHA, { kind: 'changed', tests: ['test_x'], said: '' })).end, 'slept')
  assert.deepEqual(w.said, ['  changed tests abc1234: the Mac slept during the run: it does not count, run again'])
})

test("the night's run is the full suite: no names", async () => {
  const w = world()
  await suite(w, SHA, { kind: 'nightly', tests: [], said: '' })
  assert.deepEqual(w.ran, [`run 4 ${LOG}`])
})

test('a run the Mac slept through more than a minute does not count; a minute does', async () => {
  const w = world({ runs: [FAILED], slept: [100, 161] })
  assert.deepEqual(await suite(w, SHA), { end: 'slept', log: LOG, failed: [] })
  assert.deepEqual(w.said, ['  suite abc1234: the Mac slept during the run: it does not count, run again'])
  const minute = world({ runs: [FAILED], slept: [100, 160] })
  assert.equal((await suite(minute, SHA)).end, 'passed')                 // its rerun passed
})

test('a rerun the Mac slept through more than a minute does not count either: no flake, no failure, run again', async () => {
  const again = ['== tests', ...failure('ERROR', 'test_a', 'test_x.A', 'OSError: timed out'), 'Ran 1 test in 1s',
    'SOME CHECKS FAILED (Ran 1 test)']
  const w = world({ runs: [FAILED, again], slept: [100, 100, 161] })
  assert.deepEqual(await suite(w, SHA), { end: 'slept', log: LOG, failed: [] })
  assert.equal(w.said.at(-1), '  suite abc1234: the Mac slept during the rerun: it does not count, run again')
  assert.deepEqual(w.added, [])
  const minute = world({ runs: [FAILED, again], slept: [100, 100, 160] })
  assert.equal((await suite(minute, SHA)).end, 'failed')
})

test('a failed check and no failed module: its last line, the log, the check to queue', async () => {
  const log = ['== syntax', 'FAIL a file does not parse', 'SOME CHECKS FAILED (Ran 900 tests)']
  const w = world({ runs: [log] })
  assert.deepEqual(await suite(w, SHA), { end: 'failed', log: LOG, failed: ['FAIL check.syntax: a file does not parse'] })
  assert.deepEqual(w.said, [`  suite abc1234: SOME CHECKS FAILED (Ran 900 tests) (see ${LOG})`])
})

test('the failed tests rerun by name, 4 at a time; passed then, they are flakes', async () => {
  const w = world({ runs: [FAILED, PASSED] })
  assert.deepEqual(await suite(w, SHA), { end: 'passed', log: LOG, failed: [] })
  assert.equal(JOBS, 4)
  assert.deepEqual(w.ran, [`run 4 ${LOG}`, `run 4 ${LOG}.rerun test_x.A.test_a`])
  assert.deepEqual(w.said, ['  suite abc1234 (12 min): failed test_x - rerunning 1, 4 at a time · Ran 900 tests',
    '    FAIL test_x.A.test_a: AssertionError: 1 != 2', '  rerun passed: flakes under load', '  flaky test_a: bugs place 1 of 1'])
  assert.equal(w.flakyText, '2026-10-07 14:41 abc1234 test_x.A.test_a\n')
  assert.equal(w.added[0].title, 'test_a passes every time.')
})

test('the rerun takes the modules when a setUpClass broke or a module has no named test', async () => {
  assert.deepEqual(rerunOf(['test_x'], ['test_x.A.test_a', 'test_x.B.test_b']), ['test_x.A.test_a', 'test_x.B.test_b'])
  assert.deepEqual(rerunOf(['test_x', 'test_y'], ['test_x.A.test_a', 'test_y.C.setUpClass']), ['test_x', 'test_y'])
  assert.deepEqual(rerunOf(['test_x', 'test_y'], ['test_x.A.test_a']), ['test_x', 'test_y'])   // test_y hung
  assert.deepEqual(rerunOf(['test_x'], ['test_x.A.test_a', 'check.syntax']), ['test_x'])
  assert.deepEqual(rerunOf(['test_x'], []), ['test_x'])
  assert.deepEqual(failedModules(['== failed: test_y 1/2', '== failed: test_x', '== failed: test_y 2/2', '== failed: ']),
    ['test_x', 'test_y'])
})

test("a rerun that ran no test: the full run's failures stand, with what went wrong", async () => {
  const w = world({ runs: [FAILED, ['== tests', 'ImportError: could not import ' + 'x'.repeat(100), 'SOME CHECKS FAILED']] })
  assert.deepEqual(await suite(w, SHA), { end: 'failed', log: LOG, failed: ['FAIL test_x.A.test_a: AssertionError: 1 != 2'] })
  assert.equal(w.said.at(-1), `  the rerun ran no test (ImportError: could not import ${'x'.repeat(50)}): the full run's` +
    ' failures stand')
  const silent = world({ runs: [FAILED, ['Ran 0 tests in 0s', 'SOME CHECKS FAILED']] })
  await suite(silent, SHA)
  assert.equal(silent.said.at(-1), "  the rerun ran no test (): the full run's failures stand")
})

test('a rerun that failed too names its own failures, and its log stands', async () => {
  const again = ['== tests', ...failure('ERROR', 'test_a', 'test_x.A', 'OSError: no port'), 'Ran 1 test in 1s',
    'SOME CHECKS FAILED (Ran 1 test)']
  const w = world({ runs: [FAILED, again] })
  assert.deepEqual(await suite(w, SHA), { end: 'failed', log: LOG + '.rerun', failed: ['ERROR test_x.A.test_a: OSError: no port'] })
  assert.deepEqual(w.said.slice(2), [`  rerun failed too (see ${LOG}.rerun)`, '    ERROR test_x.A.test_a: OSError: no port'])
  assert.deepEqual(w.added, [])
})

test('a run a ticket session stopped: yielded, no flake and no bug item; its rerun stopped too', async () => {
  const run = world({ runs: [{ yielded: [WAITS] }] })
  assert.deepEqual(await suite(run, SHA), { end: 'yielded', log: LOG, failed: [], yielded: [WAITS] })
  assert.deepEqual([run.said, run.added, run.flakyText], [[], [], ''])
  const rerun = world({ runs: [FAILED, { yielded: [WAITS] }] })
  assert.deepEqual(await suite(rerun, SHA), { end: 'yielded', log: LOG, failed: [], yielded: [WAITS] })
  assert.deepEqual([rerun.added, rerun.flakyText], [[], ''])
})
