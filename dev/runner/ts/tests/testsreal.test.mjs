// The tests job run for real: run-queue.sh tests by node (testsloop.ts, suite.ts, testpick.ts, bugitems.ts, the real
// world in testsworld.mjs, pickworld.mjs and world.mjs's bugWorld) in a temp HOME (homekit.mjs) with git and a fake
// tests/run.sh: a first release tested in ../pr-watch-work/test by the full suite (the night's run) and passed; a
// failure that fails in the rerun too queued as a bug item in the tests runner's inbox (the real queue-add), a flake
// in flaky.log and an item; tests-job.json, .tested-tag; a later release's changed files' tests as a fake
// tests/changed.py names them, the pictures left out; queue-bugs: each failure an item, none in the bug runner's inbox,
// one queued already said and not queued again. The parts on made-up worlds: suite.test.mjs, testsloop.test.mjs,
// testpick.test.mjs, bugitems.test.mjs. It was devboard/tests/test_testsjob.py and test_bugitems.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { isoSeconds } from '../../../devboard/hooks/reader/clock.ts'
import { home, read, SAID, STAMP, write } from './homekit.mjs'

const WORK = '# Work\n\n## Bugs (in order)\n\n## Queue (in order)\n\n1. **Something.** *(S · feature)* Text.\n'
// A fake tests/run.sh: its call in ~/runs.log, its output the next file in ~/outputs (none left: passed); after the
// last one, Stop is pressed, so the job ends at its next look
const RUN = `#!/bin/sh
echo "TEST_JOBS=$TEST_JOBS T=\${T:-} LOG=\${LOG:-} TEST=\${TEST:-} args=$*" >> "$HOME/runs.log"
next=$(ls "$HOME/outputs" 2>/dev/null | head -1)
if [ -n "$next" ]; then cat "$HOME/outputs/$next"; rm "$HOME/outputs/$next"; else echo "ALL CHECKS PASSED (Ran 3 tests)"; fi
[ -n "$(ls "$HOME/outputs" 2>/dev/null)" ] || echo "2026-10-07T18:02:00 after" > "$TOOLS/state/STOPPED"
`
const D = '-'.repeat(70)
const E = '='.repeat(70)
const FAILED = ['== tests', E, 'FAIL: test_a (tests.test_x.A)', D, 'Traceback (most recent call last):',
  'AssertionError: 1 != 2', '', '== failed: test_x 1/2', 'Ran 9 tests in 1s', 'SOME CHECKS FAILED'].join('\n') + '\n'
const AGAIN = ['== tests', E, 'FAIL: test_a (tests.test_x.A)', D, 'Traceback (most recent call last):',
  'AssertionError: 1 != 3', '', 'Ran 1 test in 1s', 'SOME CHECKS FAILED'].join('\n') + '\n'
const SUITE = ['== tests', E, 'FAIL: test_a (tests.test_x.A)', D, 'Traceback (most recent call last):',
  '  File "tests/test_x.py", line 10, in test_a', 'AssertionError: 1 != 2', '', E,
  'ERROR: setUpClass (tests.test_y.C)', D, 'Traceback (most recent call last):', 'OSError: no port', '',
  D, 'Ran 2 tests in 0.1s', '== syntax', 'FAIL a file does not parse', 'SOME CHECKS FAILED'].join('\n') + '\n'
// A fake tests/changed.py (PR Watch's own, Python): its arguments in ~/changed.log; it names a module and test_pages
const CHANGED = `import os, sys
with open(os.path.join(os.environ["HOME"], "changed.log"), "a") as f:
    f.write(" ".join(sys.argv[1:]) + "\\n")
print("test_x\\ntest_pages")
`
const PAGES = 'import unittest\n\n\nclass Colours(unittest.TestCase):\n    pass\n\n\nclass Pages(unittest.TestCase):\n' +
  '    pass\n\n\nclass Pictures(unittest.TestCase):\n    pass\n'

function testsHome(it) {
  const h = home(it)
  h.test = join(h.work, 'test')
  const origin = join(h.home, 'origin.git')
  h.git(h.home, 'init', '-q', '--bare', '-b', 'main', origin)
  write(join(h.repo, 'tests', 'run.sh'), RUN, 0o755)
  write(join(h.repo, 'WORK.md'), WORK)
  h.git(h.repo, 'init', '-q', '-b', 'main')
  h.git(h.repo, 'add', '-A')
  h.git(h.repo, 'commit', '-q', '-m', 'v1.2.0')
  h.git(h.repo, 'tag', 'v1.2.0')
  h.git(h.repo, 'remote', 'add', 'origin', origin)
  h.git(h.repo, 'push', '-q', '--tags', 'origin', 'main')
  h.git(h.repo, 'fetch', '-q', 'origin')
  h.git(h.repo, 'worktree', 'add', '-q', '--detach', h.test)
  h.git(h.repo, 'worktree', 'add', '-q', '--detach', join(h.work, 'dev'))   // the build's WORK.md
  h.sha = h.git(h.repo, 'rev-parse', 'v1.2.0')
  write(h.state('queue.log'), '')
  // origin/main scanned already: the SonarQube look (sonar.ts) scans nothing, never the live server; again after a
  // test pushes a new main
  h.scanned = () => write(h.state('sonar-seen.json'),
    JSON.stringify({ keys: [], commit: h.git(h.repo, 'rev-parse', 'origin/main'), at: '' }))
  h.scanned()
  h.outputs = (...texts) => texts.forEach((text, n) => write(join(h.home, 'outputs', `${n}.txt`), text))
  h.job = () => JSON.parse(read(h.state('tests-job.json')))
  h.runs = () => read(join(h.home, 'runs.log')).split('\n').filter(Boolean)
  h.suiteLog = () => join(h.t, 'sessions', `suite-${h.sha.slice(0, 7)}.log`)
  h.items = () => {
    const dir = join(h.t, 'inbox', 'tests')
    return existsSync(dir) ? readdirSync(dir).filter((n) => n.endsWith('.item')).sort() : []
  }
  return h
}

test('a new release is tested in ../pr-watch-work/test by the full suite and passes; Stop ends the job', async (it) => {
  const h = testsHome(it)
  const r = await h.ok(h.runQueue(['tests']))
  const log = h.log()
  assert.match(log, new RegExp(SAID + "tests v1\\.2\\.0: the full suite, the night's run, beside the builds\n"))
  assert.match(log, new RegExp(SAID + `  suite ${h.sha.slice(0, 7)}: ALL CHECKS PASSED \\(Ran 3 tests\\) · 0 min\n`))
  assert.match(log, new RegExp(SAID + 'tests v1\\.2\\.0: passed\n' + STAMP + 'tests: stopped by you\n$'))
  assert.ok(r.out.includes('tests v1.2.0: passed'))  // on the tmux pane too
  assert.deepEqual(h.runs(), ['TEST_JOBS=4 T= LOG= TEST= args='])   // no runner folder passed on
  assert.equal(h.git(h.test, 'rev-parse', 'HEAD'), h.sha)
  assert.equal(read(h.state('.tested-tag')), 'v1.2.0\n')
  assert.match(read(h.state('.night-ran')), /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\n$/)
  const job = h.job()
  assert.deepEqual([job.state, job.tag, job.lastDone.state, job.lastDone.kind], ['off', 'v1.2.0', 'passed', 'nightly'])
  assert.equal(read(h.suiteLog()), 'ALL CHECKS PASSED (Ran 3 tests)\n')
})

test('a test that fails alone too becomes a bug item in the tests runner\'s inbox', async (it) => {
  const h = testsHome(it)
  h.outputs(FAILED, AGAIN)
  await h.ok(h.runQueue(['tests']))
  assert.deepEqual(h.runs(), ['TEST_JOBS=4 T= LOG= TEST= args=', 'TEST_JOBS=4 T= LOG= TEST= args=test_x.A.test_a'])
  const log = h.log()
  assert.match(log, new RegExp(SAID + `  suite ${h.sha.slice(0, 7)} \\(0 min\\): failed test_x - rerunning 1, 4 at a time\n` +
    STAMP + '    FAIL test_x\\.A\\.test_a: AssertionError: 1 != 2\n'))
  assert.match(log, new RegExp(SAID + '  tests v1\\.2\\.0: test_x\\.A\\.test_a: tests place 1 of 1: '))
  assert.ok(read(join(h.t, 'inbox', 'tests', '01-bug-test_x-A-test_a.item')).includes('First error: AssertionError: 1 != 3.'))
  const job = h.job()
  assert.deepEqual([job.lastDone.state, job.failed, job.queued], ['failed', ['test_x.A.test_a'], ['test_x.A.test_a']])
  assert.equal(read(h.suiteLog() + '.rerun'), AGAIN)
})

test('a test that passes alone is a flake: flaky.log and an item', async (it) => {
  const h = testsHome(it)
  h.outputs(FAILED)
  await h.ok(h.runQueue(['tests']))
  assert.match(h.log(), new RegExp(SAID + '  rerun passed: flakes under load\n' + STAMP + '  flaky test_a: tests place '))
  assert.match(read(h.state('flaky.log')), new RegExp(`^\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d ${h.sha.slice(0, 7)} test_x\\.A\\.test_a\n$`))
  assert.deepEqual(h.items(), ['01-flaky-test_a.item'])
  assert.equal(h.job().lastDone.state, 'passed')
})

test("a later release runs only its changed files' tests, the pictures left out", async (it) => {
  const h = testsHome(it)
  write(h.state('.tested-tag'), 'v1.2.0\n')
  write(h.state('.night-ran'), isoSeconds(new Date()) + '\n')   // the night's: done
  write(join(h.repo, 'tests', 'changed.py'), CHANGED)
  write(join(h.repo, 'tests', 'test_pages.py'), PAGES)
  write(join(h.repo, 'tests', 'test_x.py'), '')
  write(join(h.repo, 'bin', 'x.py'), 'x = 1\n')
  h.git(h.repo, 'add', '-A')
  h.git(h.repo, 'commit', '-q', '-m', 'v1.2.1')
  h.git(h.repo, 'tag', 'v1.2.1')
  h.git(h.repo, 'push', '-q', '--tags', 'origin', 'main')
  h.git(h.repo, 'fetch', '-q', 'origin')
  h.scanned()
  await h.ok(h.runQueue(['tests']))
  assert.equal(read(join(h.home, 'changed.log')), 'bin/x.py tests/changed.py tests/test_pages.py tests/test_x.py\n')
  assert.deepEqual(h.runs(), ['TEST_JOBS=4 T= LOG= TEST= args=test_x test_pages.Colours test_pages.Pages'])
  const sha = h.git(h.repo, 'rev-parse', 'v1.2.1')
  assert.match(h.log(), new RegExp(SAID + "tests v1\\.2\\.1: the changed files' tests \\(4 files since v1\\.2\\.0\\), beside the " +
    `builds\n${STAMP}  changed tests ${sha.slice(0, 7)}: ALL CHECKS PASSED \\(Ran 3 tests\\) · 0 min\n`))
  assert.deepEqual([h.job().lastDone.kind, read(h.state('.tested-tag'))], ['changed', 'v1.2.1\n'])
})

test('queue-bugs: each failure an item in the tests inbox, none in the bug runner\'s; one queued already is said, not again',
  async (it) => {
    const h = testsHome(it)
    const suite = join(h.t, 'sessions', 'suite-abc1234.log')
    write(suite, SUITE)
    const r = await h.ok(h.runQueue(['queue-bugs', 'v1.2.0', suite]))
    assert.deepEqual(h.items(), ['01-bug-test_x-A-test_a.item', '02-bug-test_y-C-setUpClass.item', '03-bug-check-syntax.item'])
    assert.ok(read(join(h.t, 'inbox', 'tests', '01-bug-test_x-A-test_a.item')).startsWith(
      '**test_x.A.test_a fails on v1.2.0.** *(S · bug)* Found by the tests job on release v1.2.0 ('))
    assert.ok(r.out.includes('  tests v1.2.0: check.syntax: tests place'))   // on the tmux pane too
    const names = ['test_x.A.test_a', 'test_y.C.setUpClass', 'check.syntax']
    assert.deepEqual([h.job().state, h.job().failed, h.job().queued], ['failed', names, names])
    await h.ok(h.runQueue(['queue-bugs', 'v1.2.1', suite]))
    assert.equal(h.items().length, 3)
    assert.match(h.log(), new RegExp(SAID + '  tests v1\\.2\\.1: test_x\\.A\\.test_a already queued(\n|$)'))
    assert.deepEqual([existsSync(join(h.t, 'inbox', 'bugs')) ? readdirSync(join(h.t, 'inbox', 'bugs')) : [],
      readdirSync(join(h.t, 'inbox')).filter((n) => n.endsWith('.item'))], [[], []])
  })
