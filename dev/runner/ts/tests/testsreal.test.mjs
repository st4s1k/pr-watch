// The tests job run for real: run-queue.sh tests by node (testsloop.ts, suite.ts, testpick.ts, bugitems.ts, the real
// world in testsworld.mjs, pickworld.mjs and world.mjs's bugWorld) in a temp HOME (homekit.mjs) with git and a fake
// cargo (~/.cargo/bin/cargo): a first release tested in ../pr-watch-work/test by the full suite (the night's run) and passed; a
// failure that fails in the rerun too queued as a bug item in the tests runner's queue folder (the real queue-add), a flake
// in flaky.log and an item; tests-job.json, .tested-tag; a later release's changed files' crates and their dependents
// (the fake cargo metadata names them); queue-bugs: each failure an item, none in the bug runner's queue,
// one queued already said and not queued again. The parts on made-up worlds: suite.test.mjs, testsloop.test.mjs,
// testpick.test.mjs, bugitems.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { isoSeconds } from '../../../devboard/hooks/reader/clock.ts'
import { home, read, SAID, STAMP, write } from './homekit.mjs'

// A fake cargo: its call in ~/cargo.log; metadata names two packages, pa (lib) and pb (bin, depends on pa), under the
// workspace; nextest prints the next file in ~/outputs (none left: passed) and exits 100 when it holds a FAIL line;
// after the last one, Stop is pressed, so the job ends at its next look; test --doc passes
const CARGO = `#!/bin/sh
echo "$*" >> "$HOME/cargo.log"
case "$1" in
metadata) printf '{"packages":[{"name":"pa","manifest_path":"%s/crates/a/Cargo.toml","targets":[{"kind":["lib"]}],"dependencies":[]},{"name":"pb","manifest_path":"%s/crates/b/Cargo.toml","targets":[{"kind":["bin"]}],"dependencies":[{"name":"pa"}]}]}' "$PWD" "$PWD" ;;
nextest)
  next=$(ls "$HOME/outputs" 2>/dev/null | head -1)
  status=0
  if [ -n "$next" ]; then cat "$HOME/outputs/$next"; grep -q ' FAIL ' "$HOME/outputs/$next" && status=100; rm "$HOME/outputs/$next"
  else echo "     Summary [   1.0s] 3 tests run: 3 passed, 0 skipped"; fi
  [ -n "$(ls "$HOME/outputs" 2>/dev/null)" ] || echo "2026-10-07T18:02:00 after" > "$TOOLS/state/STOPPED"
  exit $status ;;
test) echo "doctests: ok" ;;
esac
`
const FAILED = [
  '        PASS [   0.1s] (1/9) pa other',
  '        FAIL [   1.0s] (2/9) pa a::b',
  "    thread 'a::b' (1) panicked at crates/a/src/lib.rs:5:9:",
  '    assertion failed: 1 == 2',
  '     Summary [   2.0s] 9 tests run: 8 passed, 1 failed, 0 skipped'].join('\n') + '\n'
const AGAIN = FAILED.replace('1 == 2', '1 == 3').replace('9 tests run: 8 passed', '1 test run: 0 passed')
const SUITE = [
  '        FAIL [   1.0s] (2/9) pa a::b',
  "    thread 'a::b' (1) panicked at crates/a/src/lib.rs:5:9:",
  '    boom one',
  '        FAIL [   1.0s] (3/9) pb::bin/pb c::d',
  "    thread 'c::d' (1) panicked at crates/b/src/main.rs:5:9:",
  '    boom two',
  '     Summary [   2.0s] 9 tests run: 7 passed, 2 failed, 0 skipped'].join('\n') + '\n'
const NAME = 'pa::a::b'

function testsHome(it) {
  const h = home(it)
  h.test = join(h.work, 'test')
  const origin = join(h.home, 'origin.git')
  h.git(h.home, 'init', '-q', '--bare', '-b', 'main', origin)
  write(join(h.home, '.cargo', 'bin', 'cargo'), CARGO, 0o755)
  write(join(h.repo, 'Cargo.toml'), '[workspace]\nmembers = []\n')
  write(join(h.repo, 'crates', 'b', 'src', 'main.rs'), '')
  h.git(h.repo, 'init', '-q', '-b', 'main')
  h.git(h.repo, 'add', '-A')
  h.git(h.repo, 'commit', '-q', '-m', 'v1.2.0')
  h.git(h.repo, 'tag', 'v1.2.0')
  h.git(h.repo, 'remote', 'add', 'origin', origin)
  h.git(h.repo, 'push', '-q', '--tags', 'origin', 'main')
  h.git(h.repo, 'fetch', '-q', 'origin')
  h.git(h.repo, 'worktree', 'add', '-q', '--detach', h.test)
  h.git(h.repo, 'worktree', 'add', '-q', '--detach', join(h.work, 'dev'))   // the build folder
  h.sha = h.git(h.repo, 'rev-parse', 'v1.2.0')
  write(h.state('queue.log'), '')
  // origin/main scanned already: the SonarQube look (sonar.ts) scans nothing, never the live server; again after a
  // test pushes a new main
  h.scanned = () => write(h.state('sonar-seen.json'),
    JSON.stringify({ keys: [], commit: h.git(h.repo, 'rev-parse', 'origin/main'), at: '' }))
  h.scanned()
  h.outputs = (...texts) => texts.forEach((text, n) => write(join(h.home, 'outputs', `${n}.txt`), text))
  h.job = () => JSON.parse(read(h.state('tests-job.json')))
  h.calls = () => read(join(h.home, 'cargo.log')).split('\n').filter(Boolean).filter((l) => !l.startsWith('metadata'))
  h.suiteLog = () => join(h.t, 'sessions', `suite-${h.sha.slice(0, 7)}.log`)
  h.items = (lane = 'tests') => {                    // the lane's items in the queue folder
    const dir = join(h.t, 'queue', lane)
    return existsSync(dir) ? readdirSync(dir).filter((n) => n.endsWith('.json')).sort() : []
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
  assert.deepEqual(h.calls(), ['nextest run --no-fail-fast --test-threads 4 --workspace', 'test --doc --workspace'])
  assert.equal(h.git(h.test, 'rev-parse', 'HEAD'), h.sha)
  assert.equal(read(h.state('.tested-tag')), 'v1.2.0\n')
  assert.match(read(h.state('.night-ran')), /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\n$/)
  const job = h.job()
  assert.deepEqual([job.state, job.tag, job.lastDone.state, job.lastDone.kind], ['off', 'v1.2.0', 'passed', 'nightly'])
  assert.match(read(h.suiteLog()), /Summary .*3 tests run: 3 passed, 0 skipped\ndoctests: ok\n$/)
})

test("a test that fails alone too becomes a bug item named as nextest names it, in the tests runner's queue folder", async (it) => {
  const h = testsHome(it)
  h.outputs(FAILED, AGAIN)
  await h.ok(h.runQueue(['tests']))
  assert.equal(h.calls().length, 3)                  // the full run and its doctests, then the rerun alone
  assert.match(h.calls()[2], /^nextest run --no-fail-fast --test-threads 4 --workspace -E package\(=pa\) & \(test\(=a::b\)/)
  const log = h.log()
  assert.match(log, new RegExp(SAID + `  suite ${h.sha.slice(0, 7)} \\(0 min\\): failed pa - rerunning 1, 4 at a time · Ran 9 tests\n` +
    STAMP + '    FAIL pa::a::b: assertion failed: 1 == 2\n'))
  assert.match(log, new RegExp(SAID + '  tests v1\\.2\\.0: pa::a::b: tests place 1 of 1: '))
  assert.ok(read(join(h.t, 'queue', 'items', 'bug-pa-a-b.md')).includes('First error: assertion failed: 1 == 3.'))
  assert.deepEqual(h.items(), ['bug-pa-a-b.json'])
  const job = h.job()
  assert.deepEqual([job.lastDone.state, job.failed, job.queued], ['failed', [NAME], [NAME]])
  assert.equal(read(h.suiteLog() + '.rerun'), AGAIN)
})

test('a test that passes alone is a flake: flaky.log and an item', async (it) => {
  const h = testsHome(it)
  h.outputs(FAILED)
  await h.ok(h.runQueue(['tests']))
  assert.match(h.log(), new RegExp(SAID + '  rerun passed: flakes under load\n' + STAMP + '  flaky pa::a::b: tests place '))
  assert.match(read(h.state('flaky.log')), new RegExp(`^\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d ${h.sha.slice(0, 7)} pa::a::b\n$`))
  assert.deepEqual(h.items(), ['flaky-pa-a-b.json'])
  assert.equal(h.job().lastDone.state, 'passed')
})

test("a later release runs only its changed files' crates and their dependents", async (it) => {
  const h = testsHome(it)
  write(h.state('.tested-tag'), 'v1.2.0\n')
  write(h.state('.night-ran'), isoSeconds(new Date()) + '\n')   // the night's: done
  write(join(h.repo, 'crates', 'a', 'src', 'lib.rs'), 'x = 1\n')
  h.git(h.repo, 'add', '-A')
  h.git(h.repo, 'commit', '-q', '-m', 'v1.2.1')
  h.git(h.repo, 'tag', 'v1.2.1')
  h.git(h.repo, 'push', '-q', '--tags', 'origin', 'main')
  h.git(h.repo, 'fetch', '-q', 'origin')
  h.scanned()
  await h.ok(h.runQueue(['tests']))
  assert.deepEqual(h.calls(), ['nextest run --no-fail-fast --test-threads 4 -p pa -p pb', 'test --doc -p pa'])
  const sha = h.git(h.repo, 'rev-parse', 'v1.2.1')
  assert.match(h.log(), new RegExp(SAID + "tests v1\\.2\\.1: the changed files' tests \\(1 file since v1\\.2\\.0: pa pb\\), beside the " +
    `builds\n${STAMP}  changed tests ${sha.slice(0, 7)}: ALL CHECKS PASSED \\(Ran 3 tests\\) · 0 min\n`))
  assert.deepEqual([h.job().lastDone.kind, read(h.state('.tested-tag'))], ['changed', 'v1.2.1\n'])
})

test('queue-bugs: each failure an item in the tests queue folder, none in the bug runner\'s; one queued already is said, not again',
  async (it) => {
    const h = testsHome(it)
    const suite = join(h.t, 'sessions', 'suite-abc1234.log')
    write(suite, SUITE)
    const r = await h.ok(h.runQueue(['queue-bugs', 'v1.2.0', suite]))
    assert.deepEqual(h.items(), ['bug-pa-a-b.json', 'bug-pb-bin-pb-c-d.json'])
    assert.ok(read(join(h.t, 'queue', 'items', 'bug-pa-a-b.md')).startsWith('Found by the tests job on release v1.2.0 ('))
    assert.ok(r.out.includes('  tests v1.2.0: pa::a::b: tests place'))   // on the tmux pane too
    const names = [NAME, 'pb::bin/pb::c::d']
    assert.deepEqual([h.job().state, h.job().failed, h.job().queued], ['failed', names, names])
    await h.ok(h.runQueue(['queue-bugs', 'v1.2.1', suite]))
    assert.equal(h.items().length, 2)
    assert.match(h.log(), new RegExp(SAID + '  tests v1\\.2\\.1: pa::a::b already queued(\n|$)'))
    assert.deepEqual([h.items('bugs'), h.items('app'), existsSync(join(h.t, 'inbox'))], [[], [], false])
  })
