// The tests job's bug items (runner/ts/bugitems.ts) on a made-up world: the failed tests read as failed-tests.py read
// them (a name outside ASCII too), the items' text as the bash wrote it, a test queued already, at most 8 new ones, a
// refused item, the flakes and flaky.log. The bash side, node and the real queue-add:
// testsreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { failedLines } from '../../../devboard/hooks/reader/failedtests.ts'
import { failedOf, flakyDays, inQueue, namesATest, queueBugs, queueFlakes } from '../bugitems.ts'
import { bugWorld } from '../world.mjs'
import { tempDir } from './tempdir.mjs'

const AT = new Date(2026, 9, 7, 14, 41)
const D = '-'.repeat(70)
const E = '='.repeat(70)

// A suite log: two tests, a class whose setUpClass broke, the first test again, two checks
const LOG = ['== tests', 'test_a (tests.test_x.A) ... FAIL', '', E, 'FAIL: test_a (tests.test_x.A)', 'A docstring line.', D,
  'Traceback (most recent call last):', '  File "tests/test_x.py", line 10, in test_a', '    self.assertEqual(1, 2)',
  'AssertionError: 1 != 2 : the two', 'differ here', '', E, 'ERROR: test_b (tests.test_x.B)', D,
  'Traceback (most recent call last):', '  File "tests/test_x.py", line 30, in test_b', '    open("x")',
  'FileNotFoundError: ' + 'no x '.repeat(40), '', E, 'ERROR: setUpClass (tests.test_y.C)', D,
  'Traceback (most recent call last):', '  File "y", line 1', '', D, E, 'FAIL: test_a (tests.test_x.A)', D,
  'Traceback (most recent call last):', 'AssertionError: again', '', D, 'Ran 3 tests in 0.1s', '== company strings',
  'bin/y.py:3: acme', 'docs/z.md:9: acme', 'FAIL found personal or company strings', '== syntax',
  'FAIL a file does not parse', 'SOME CHECKS FAILED (Ran 3 tests)']

// failed-tests.py's lines for LOG, as it printed them
const PRINTED = ['FAIL test_x.A.test_a: AssertionError: 1 != 2 : the two',
  'ERROR test_x.B.test_b: FileNotFoundError: ' + 'no x '.repeat(23) + 'no…',
  'ERROR test_y.C.setUpClass: (no error line)',
  'FAIL check.company-strings: found personal or company strings (bin/y.py:3, docs/z.md:9)',
  'FAIL check.syntax: a file does not parse']

// A made-up runner world: what it said, the items queue-add took, the tests job's steps, flaky.log; <refuse>: the items
// queue-add refuses
function world({ queue = '', flaky = '', refuse = () => false } = {}) {
  const w = {
    said: [], added: [], steps: [], queued: queue, flakyText: flaky,
    now: () => AT,
    queue: () => w.queued,
    add: (item) => {
      w.added.push(item)
      if (refuse(item)) return { ok: false, said: 'not queued: its bold title has no closing **' }
      w.queued += '\n' + item.text                    // the inbox has it now
      return { ok: true, said: `bugs place ${w.added.length} of 3: after '(top)', before '(end)'` }
    },
    say: (line) => w.said.push(line),
    testsJob: (step, tag, t) => w.steps.push(`${step} ${tag} ${t}`),
    flakyLog: () => w.flakyText,
    flaky: (line) => { w.flakyText += line },
  }
  return w
}

test('the failed tests and checks read as failed-tests.py printed them, a long error cut at 160', () => {
  assert.deepEqual(failedLines(LOG), PRINTED)
  assert.equal([...PRINTED[1]].length, 160)
})

test('a name with a letter outside ASCII reads as Python read it', () => {
  const log = [E, 'FAIL: test_a (tests.test_ü.A)', D, 'Traceback (most recent call last):', 'AssertionError: no', '',
    '== company strings', 'docs/über.md:3: acme', 'FAIL found personal or company strings']
  assert.deepEqual(failedLines(log), ['FAIL test_ü.A.test_a: AssertionError: no',
    'FAIL check.company-strings: found personal or company strings (docs/über.md:3)'])
})

test("a plugin's test keeps its full name, so its item check can run it", () => {
  const log = [E, 'FAIL: test_a (reviews.tests.test_api.Contract)', D, 'Traceback (most recent call last):', 'AssertionError: no', '']
  assert.deepEqual(failedLines(log), ['FAIL reviews.tests.test_api.Contract.test_a: AssertionError: no'])
})

test('a line read as the runner reads it: the test, and the error after the first ": "', () => {
  assert.deepEqual(failedOf(PRINTED[0]), { test: 'test_x.A.test_a', error: 'AssertionError: 1 != 2 : the two' })
  assert.deepEqual(failedOf(PRINTED[3]).test, 'check.company-strings')
  assert.ok(namesATest('test_x.A.test_a'))
  for (const t of ['test_y.C.setUpClass', 'check.syntax', 'test_x.A']) assert.ok(!namesATest(t), t)
})

test('each failure becomes a bug item with the text the bash wrote; tests-job.json says failed, then queued', () => {
  const w = world()
  assert.equal(queueBugs(w, 'v1.2.0', '/s/suite.log.rerun', PRINTED.slice(0, 1).concat(PRINTED.slice(4))), 2)   // both new
  assert.deepEqual(w.added.map((i) => i.name), ['bug-test_x-A-test_a', 'bug-check-syntax'])
  assert.equal(w.added[0].text, '**test_x.A.test_a fails on v1.2.0.** *(S · bug)* Found by the tests job' +
    ' on release v1.2.0 (2026-10-07 14:41), and it fails in the rerun too. First error: AssertionError: 1 != 2 : the two. Alone:' +
    ' `tests/run.sh test_x.A.test_a`. Find why: the item that brought it (its release notes), a test written but never' +
    ' run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the' +
    ' feature changed them on purpose.\n')
  assert.equal(w.added[1].text, '**check.syntax fails on v1.2.0.** *(S · bug)* Found by the tests job on' +
    ' release v1.2.0 (2026-10-07 14:41): the check "syntax" of tests/run.sh failed, no test: a file does not parse. Every' +
    ' tests/run.sh run makes its checks first (`tests/run.sh test_decisions`). Fix what it names (the item that brought' +
    ' it: its release notes); the check stays as it is.\n')
  assert.deepEqual(w.said, ["  tests v1.2.0: test_x.A.test_a: bugs place 1 of 3: after '(top)', before '(end)'",
    "  tests v1.2.0: check.syntax: bugs place 2 of 3: after '(top)', before '(end)'"])
  assert.deepEqual(w.steps, ['failed v1.2.0 test_x.A.test_a', 'queued v1.2.0 test_x.A.test_a',
    'failed v1.2.0 check.syntax', 'queued v1.2.0 check.syntax'])
})

test('a test queued already, on an older release and its title wrapped, is said and not queued again', () => {
  const w = world({ queue: '## Bugs (in order)\n\n1. **test_x.A.test_a\n   fails on v1.1.0.** *(S · bug)* Found ...' })
  assert.equal(queueBugs(w, 'v1.2.0', 'log', PRINTED.slice(0, 1)), 0)   // none new: it holds no release
  assert.deepEqual(w.added, [])
  assert.deepEqual(w.said, ['  tests v1.2.0: test_x.A.test_a already queued'])
  assert.deepEqual(w.steps, ['failed v1.2.0 test_x.A.test_a'])
  assert.ok(!inQueue('**test_x.A.test_ab fails', '**test_x.A.test_a fails on'))
})

// <n> failures, each in a file of its own (m0.K.test_a on), and the queue's lines for the ones in <queued>
const failures = (n) => Array.from({ length: n }, (_, i) => `FAIL m${i}.K.test_a: AssertionError: no`)
const queuedOf = (ids) => ids.map((i) => `1. **m${i}.K.test_a fails on v1.0.0.** *(S · bug)* Found ...`).join('\n')

test('at most 8 new items a run: the rest are in the log', () => {
  const w = world()
  queueBugs(w, 'v2.0.0', '/s/suite-abc1234.log.rerun', failures(10))
  assert.equal(w.added.length, 8)
  assert.equal(w.said.at(-1), '  tests v2.0.0: more than 8 new failures: the rest are in /s/suite-abc1234.log.rerun')
  assert.equal(w.said.length, 9)
})

test('a test queued already takes none of the 8: 12 failures, the first 6 queued, the other 6 are queued', () => {
  const w = world({ queue: queuedOf([0, 1, 2, 3, 4, 5]) })
  queueBugs(w, 'v2.0.0', 'log', failures(12))
  assert.deepEqual(w.added.map((i) => i.name), [6, 7, 8, 9, 10, 11].map((i) => `bug-m${i}-K-test_a`))
  assert.deepEqual(w.said.slice(0, 6), [0, 1, 2, 3, 4, 5].map((i) => `  tests v2.0.0: m${i}.K.test_a already queued`))
  assert.ok(!w.said.some((l) => l.includes('more than')))
})

test('after 8 new: one queued already is still said, the next new one stops the run', () => {
  const w = world({ queue: queuedOf([3, 9]) })
  queueBugs(w, 'v2.0.0', 'log', failures(12))
  assert.deepEqual(w.added.map((i) => i.name), [0, 1, 2, 4, 5, 6, 7, 8].map((i) => `bug-m${i}-K-test_a`))
  assert.deepEqual(w.said.slice(-2), ['  tests v2.0.0: m9.K.test_a already queued',
    '  tests v2.0.0: more than 8 new failures: the rest are in log'])
  assert.ok(!w.steps.includes('failed v2.0.0 m10.K.test_a'))
})

test('8 new and the rest queued already: no "more than 8" line', () => {
  const w = world({ queue: queuedOf([8, 9]) })
  queueBugs(w, 'v2.0.0', 'log', failures(10))
  assert.equal(w.added.length, 8)
  assert.deepEqual(w.said.slice(-2), [8, 9].map((i) => `  tests v2.0.0: m${i}.K.test_a already queued`))
})

test('an item queue-add refuses takes none of the 8 queued', () => {
  const w = world({ refuse: (item) => item.name === 'bug-m0-K-test_a' })
  queueBugs(w, 'v2.0.0', 'log', failures(10))
  assert.equal(w.added.length, 9)                   // test_0 refused, test_1 to test_8 queued, test_9 not tried
  assert.equal(w.steps.filter((s) => s.startsWith('queued')).length, 8)
  assert.equal(w.said.at(-1), '  tests v2.0.0: more than 8 new failures: the rest are in log')
})

test('a queue-add that refuses each item is tried 8 times, then the run stops', () => {
  const w = world({ refuse: () => true })
  queueBugs(w, 'v2.0.0', 'log', failures(20))
  assert.equal(w.added.length, 8)
  assert.equal(w.said.at(-1), '  tests v2.0.0: 8 refused by queue-add: the rest are in log')
})

test('an item queue-add refuses is said with its reason, and not marked queued', () => {
  const w = world({ refuse: () => true })
  queueBugs(w, 'v1.2.0', 'log', PRINTED.slice(0, 1))
  assert.deepEqual(w.said, ['  tests v1.2.0: test_x.A.test_a: not queued: its bold title has no closing **'])
  assert.deepEqual(w.steps, ['failed v1.2.0 test_x.A.test_a'])
})

test('failures in one test file become one item, each test with its error; one alone keeps its own item', () => {
  const w = world()
  queueBugs(w, 'v1.2.0', 'log', ['FAIL test_x.A.test_a: AssertionError: one', 'ERROR test_x.B.test_b: KeyError: two',
    'FAIL check.syntax: a file does not parse', 'FAIL test_z.C.test_c: AssertionError: three',
    'FAIL pkg.test_w.D.test_d: AssertionError: four', 'FAIL pkg.test_w.D.test_e: AssertionError: five'])
  assert.deepEqual(w.added.map((i) => i.name), ['bug-test_x', 'bug-check-syntax', 'bug-test_z-C-test_c', 'bug-pkg-test_w'])
  assert.equal(w.added[0].title, 'test_x fails on v1.2.0: 2 tests.')
  assert.equal(w.added[0].text, '**test_x fails on v1.2.0: 2 tests.** *(S · bug)* Found by the tests job on' +
    ' release v1.2.0 (2026-10-07 14:41), and each fails in the rerun too. One build for the file (the maintainer, 2026-10-13:' +
    ' "yes I want fast development"): run each test alone, find why (the item that brought it: its release notes, a' +
    ' test written but never run, or a real break), and fix the code or the test so it passes for the right reason;' +
    ' its assertions stay unless the feature changed them on purpose. The tests: `tests/run.sh test_x.A.test_a`' +
    ' (AssertionError: one); `tests/run.sh test_x.B.test_b` (KeyError: two).\n')
  assert.equal(w.added[3].title, 'pkg.test_w fails on v1.2.0: 2 tests.')
  assert.deepEqual(w.said, ["  tests v1.2.0: test_x (2 tests): bugs place 1 of 3: after '(top)', before '(end)'",
    "  tests v1.2.0: check.syntax: bugs place 2 of 3: after '(top)', before '(end)'",
    "  tests v1.2.0: test_z.C.test_c: bugs place 3 of 3: after '(top)', before '(end)'",
    "  tests v1.2.0: pkg.test_w (2 tests): bugs place 4 of 3: after '(top)', before '(end)'"])
  assert.deepEqual(w.steps.slice(0, 4), ['failed v1.2.0 test_x.A.test_a', 'queued v1.2.0 test_x.A.test_a',
    'failed v1.2.0 test_x.B.test_b', 'queued v1.2.0 test_x.B.test_b'])
})

test('more than 3 tests in a file make it an M item; a test such an item lists is queued already', () => {
  const w = world()
  queueBugs(w, 'v1.2.0', 'log', [1, 2, 3, 4].map((i) => `FAIL test_p.P.test_${i}: AssertionError: no`))
  assert.match(w.added[0].text, /^\*\*test_p fails on v1\.2\.0: 4 tests\.\*\* \*\(M · bug\)\*/)
  const again = world({ queue: w.queued })
  queueBugs(again, 'v1.2.1', 'log', ['FAIL test_p.P.test_2: AssertionError: no'])
  assert.deepEqual(again.added, [])
  assert.deepEqual(again.said, ['  tests v1.2.1: test_p.P.test_2 already queued'])
})

test('a flake: a line in flaky.log and an item; a class, a setUpClass and a check are no test to name', () => {
  const w = world({ flaky: '2026-10-05 09:00 1111111 test_x.A.test_a\n2026-10-01 08:00 2222222 test_x.A.test_a\n' +
    '2026-10-05 10:00 3333333 test_x.A.test_a\n2026-10-06 10:00 4444444 other.O.test_a\n' })
  queueFlakes(w, 'abc1234def', PRINTED)
  assert.deepEqual(w.added.map((i) => i.name), ['flaky-test_a', 'flaky-test_b'])
  assert.equal(w.added[0].text, '**test_a passes every time.** *(S · bug)* Flaky: it failed in the run of abc1234' +
    ' on 2026-10-07 14:41 and passed in the rerun. First error: AssertionError: 1 != 2 : the two. DECISIONS "A flaky test is a' +
    ' bug": find why it fails under load (state shared with another test, a wait on time, a read the test does not' +
    ' wait for) and fix the test or the code; its assertions stay. Alone: `tests/run.sh test_x.A.test_a`. Flaky before' +
    ' (2026-10-01 2026-10-05): rewrite it or delete it, never retry around it.\n')
  assert.ok(!w.added[1].text.includes('Flaky before'))
  assert.ok(w.flakyText.endsWith('2026-10-07 14:41 abc1234 test_x.A.test_a\n2026-10-07 14:41 abc1234 test_x.B.test_b\n'))
  assert.deepEqual(w.said, ["  flaky test_a: bugs place 1 of 3: after '(top)', before '(end)'",
    "  flaky test_b: bugs place 2 of 3: after '(top)', before '(end)'"])
  assert.deepEqual(w.steps, [])
})

test('a flake queued already, or with the same name as one queued in this run, goes in flaky.log only', () => {
  const w = world({ queue: '1. **test_a passes every time.** *(S · bug)* Flaky: ...' })
  queueFlakes(w, 'abc1234', ['FAIL a.A.test_a: x', 'FAIL b.B.test_c: y', 'ERROR c.C.test_c: z'])
  assert.deepEqual(w.added.map((i) => i.name), ['flaky-test_c'])
  assert.deepEqual(w.said, ['  flaky test_a: already queued', "  flaky test_c: bugs place 1 of 3: after '(top)', before" +
    " '(end)'", '  flaky test_c: already queued'])
  assert.equal(w.flakyText.split('\n').filter(Boolean).length, 3)
})

test('the days a test was flaky before: each once, oldest first, that test only', () => {
  const log = '2026-10-05 09:00 1111111 a.A.test_x\n2026-09-30 08:00 2222222 a.A.test_x\n' +
    '2026-10-05 10:00 3333333 a.A.test_x\n2026-10-06 10:00 4444444 a.A.test_xy\n\n'
  assert.deepEqual(flakyDays(log, 'a.A.test_x'), ['2026-09-30', '2026-10-05'])
  assert.deepEqual(flakyDays('', 'a.A.test_x'), [])
})

test('a failure is queued in the tests queue, not in Bugs', (it) => {
  const t = tempDir(it, 'bugitems')                   // a made-up tools root: a run-queue.sh that says what it was given
  const fake = join(t, 'run-queue.sh')
  writeFileSync(fake, `#!/bin/bash\necho "$@" > "${t}/args"\necho "tests place 1 of 1"\n`)
  chmodSync(fake, 0o755)
  const w = bugWorld({ t, s: join(t, 'state'), log: join(t, 'queue.log'), tag: '', dev: t, repo: t })
  const item = { name: 'bug-x', title: 'x fails on v1.', text: '**x fails on v1.** *(S · bug)* Found by the tests job.\n' }
  assert.deepEqual(w.add(item), { ok: true, said: 'tests place 1 of 1' })
  assert.equal(readFileSync(join(t, 'args'), 'utf8'), `queue-add bug-x ${join(t, 'sessions', 'bug-x.item')} --lane tests\n`)
})

test('a page test failure queues no bug and is said in one line; the others queue', () => {
  const w = world()
  queueBugs(w, 'v1.2.3', 'log', ['FAIL test_pages.Card.test_a: no', 'FAIL test_update.U.test_b: no',
    'FAIL test_native.PageX.test_c: no'])
  assert.deepEqual(w.added.map((i) => i.title), ['test_update.U.test_b fails on v1.2.3.'])
  assert.ok(w.said.includes('  tests v1.2.3: page tests not queued: test_pages.Card.test_a, test_native.PageX.test_c'))
})

test('a ratchet failure is its own item, one per file, never a raised limit', () => {
  const w = world()
  queueBugs(w, 'v1.2.3', 'log', ['FAIL test_architecture.Ratchet.test_lines: AssertionError: bin/x.py grew: move it',
    'FAIL test_architecture.Ratchet.test_other: AssertionError: bin/y.py grew: move it'])
  assert.deepEqual(w.added.map((i) => i.title), ['bin/x.py grew past its limit in v1.2.3.', 'bin/y.py grew past its limit in v1.2.3.'])
  assert.match(w.added[0].text, /never raise tests\/architecture\.json/)
})
