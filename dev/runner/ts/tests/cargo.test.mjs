// The cargo check before a push (runner/ts/cargo.ts) on a made-up world: a commit that touches no Rust file runs
// nothing; one that does runs cargo fmt, clippy and test in the fix folder and names the steps that fail.
//   node --no-warnings --test runner/ts/tests/cargo.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { aloneOf, cargoCheck, CARGO_MISSING, failedTests, namesOf, nextestFailures, nextestFilter, ranOf, RUST, CARGO_NOTE, REFACTOR_NOTE }
  from '../cargo.ts'
import { cargoFailing } from '../ship.ts'
import { runCargo, took } from '../cargoworld.mjs'

const SHA = 'abcdef1234567'

function world(files, failing = [], tree = true) {
  const w = {
    ran: [], said: [],
    changed: () => files,
    fixTree: () => tree,
    cargoLog: (sha) => `/t/sessions/cargo-${sha.slice(0, 7)}.log`,
    cargo: (sha, log, locked = () => {}) => {
      w.ran.push([sha, log])
      locked(false)
      locked(true)
      return failing
    },
    say: (line) => w.said.push(line),
  }
  return w
}

test('no Rust file changed: cargo does not run', () => {
  const w = world(['bin/x.py', 'tests/test_x.py'])
  assert.deepEqual(cargoCheck(w, SHA), { bad: [], log: '' })
  assert.deepEqual(w.ran, [])
})

test('a Rust file changed and all pass: no step named, the log kept', () => {
  const w = world(['crates/prw/src/main.rs'])
  assert.deepEqual(cargoCheck(w, SHA), { bad: [], log: '' })
  assert.deepEqual(w.ran, [[SHA, '/t/sessions/cargo-abcdef1.log']])
  assert.ok(w.said.some((l) => l.includes('abcdef1 passes cargo')))
  assert.ok(w.said.some((l) => l.includes('abcdef1 runs cargo')))
})

test('fmt fails: the step is named with the log', () => {
  const w = world(['crates/prw/src/lib.rs'], ['fmt'])
  assert.deepEqual(cargoCheck(w, SHA), { bad: ['fmt'], log: '/t/sessions/cargo-abcdef1.log' })
  assert.ok(w.said.some((l) => l.includes('abcdef1 fails cargo: fmt')))
})

test('clippy fails: the step is named', () => {
  const w = world(['Cargo.toml'], ['clippy'])
  assert.deepEqual(cargoCheck(w, SHA).bad, ['clippy'])
})

test('the fix folder cannot be put at the commit: null, nothing run', () => {
  const w = world(['crates/prw/src/lib.rs'], [], false)
  assert.equal(cargoCheck(w, SHA), null)
  assert.deepEqual(w.ran, [])
  assert.ok(w.said.some((l) => l.includes('could not be put at abcdef1 for cargo')))
})

test('cargo is not installed: null, a line, no fix session to start', () => {
  const w = world(['crates/prw/src/lib.rs'], [CARGO_MISSING])
  assert.equal(cargoCheck(w, SHA), null)
  assert.ok(w.said.some((l) => l.includes('cargo is not installed')))
})

// A stand-in cargo that fails on the step named in FAIL; the steps it ran go to the log
function standIn(t, fail, body = '') {
  const dir = mkdtempSync(join(tmpdir(), 'cargo-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  mkdirSync(join(dir, 'fix', 'rust'), { recursive: true })
  const cargo = join(dir, 'cargo')
  writeFileSync(cargo, `#!/bin/sh\necho "ran $*"\n${body}[ "$1" = "${fail}" ] && exit 1\nexit 0\n`)
  chmodSync(cargo, 0o755)
  return { fix: join(dir, 'fix'), log: join(dir, 'sessions', 'cargo.log'), cargo }
}

test('runCargo: the first failing step stops the rest, every step is in the log', (t) => {
  const k = standIn(t, 'clippy')
  assert.deepEqual(runCargo(k.fix, k.log, k.cargo), ['clippy'])
  const log = readFileSync(k.log, 'utf8')
  assert.ok(log.includes('ran fmt') && log.includes('ran clippy') && !log.includes('ran test'))
})

test('runCargo: all pass, none named; no cargo at all names it', (t) => {
  const k = standIn(t, 'nothing')
  assert.deepEqual(runCargo(k.fix, k.log, k.cargo), [])
  const log = readFileSync(k.log, 'utf8')
  assert.ok(log.includes('ran nextest run') && log.includes('ran test --doc'))
  assert.deepEqual(runCargo(k.fix, k.log, join(k.fix, 'no-cargo')), [CARGO_MISSING])
})

test('runCargo: a failing test and a timed out test are named after the step', (t) => {
  const out = 'echo "        FAIL [   0.9s] ( 3/9) prw::jobs a_job_fails"; echo "     TIMEOUT [ 180.0s] ( 4/9) prw::serve a_test_hangs"; echo "        FAIL [   0.9s] ( 3/9) prw::jobs a_job_fails"\n'
  const k = standIn(t, 'nextest', out)
  assert.deepEqual(runCargo(k.fix, k.log, k.cargo), ['test', 'prw::jobs a_job_fails', 'prw::serve a_test_hangs'])
})

test('runCargo: nextest never stops at the first failure, the rerun neither', (t) => {
  const out = 'echo "        FAIL [   0.9s] ( 3/9) prw::jobs a_job_fails"\n'
  const k = standIn(t, 'nextest', out)
  runCargo(k.fix, k.log, k.cargo)
  const runs = readFileSync(k.log, 'utf8').split('\n').filter((l) => l.startsWith('$ cargo nextest'))
  assert.ok(runs.length && runs.every((l) => l.includes('--no-fail-fast')))
  assert.ok(readFileSync(`${k.log}.rerun`, 'utf8').includes('--no-fail-fast'))
})

test('runCargo: the doctests are their own step, after nextest', (t) => {
  const k = standIn(t, 'test')
  assert.deepEqual(runCargo(k.fix, k.log, k.cargo), ['doctest'])
})

test('failedTests: nothing named when no test failed', () => {
  assert.deepEqual(failedTests('     Summary [ 1s] 9 tests run: 9 passed\n        PASS [ 1s] ( 1/9) a b\n'), [])
})

test('runCargo: only nextest and the doctests run under the lock', (t) => {
  const bad = standIn(t, 'nothing')
  let calls = 0
  const around = (run) => { calls++; return run() }
  assert.deepEqual(runCargo(bad.fix, bad.log, '/usr/bin/false', around), ['fmt'])   // fmt fails: the lock is never asked for
  assert.equal(calls, 0)
  const k = standIn(t, 'nothing')
  assert.deepEqual(runCargo(k.fix, k.log, '/usr/bin/true', around), [])
  assert.equal(calls, 1)
  const log = readFileSync(k.log, 'utf8')
  assert.ok(log.indexOf('$ cargo clippy') < log.indexOf('$ cargo nextest run') && log.includes('$ cargo test --doc'))
})

test('the builder and fix notes ask only for tests by name', () => {
  assert.ok(!CARGO_NOTE.includes('`cargo test` must pass') && CARGO_NOTE.includes('by name'))
  const todo = cargoFailing('abc', ['test', 'prw t1'], 'l').todo
  assert.ok(!todo.includes('`$HOME/.cargo/bin/cargo nextest run` and') && todo.includes('never the whole suite'))
})

// The tests nextest failed run alone once; a stand-in nextest that fails a_job_fails in the full run only (-E: the rerun)
const FLAKY = 'echo "        FAIL [   0.9s] ( 3/9) prw::jobs a_job_fails"; case "$*" in *-E*) exit $RERUN;; esac\n'
const rerunWith = (t, again) => {
  const k = standIn(t, 'nextest', FLAKY.replace('$RERUN', again))
  const flakes = []
  return { k, flakes, bad: runCargo(k.fix, k.log, k.cargo, (run) => run(), (tests) => flakes.push(...tests)) }
}

test('runCargo: a test that fails then passes alone is a flake, and the step passes', (t) => {
  const r = rerunWith(t, 0)
  assert.deepEqual(r.bad, [])
  assert.deepEqual(r.flakes, ['prw::jobs a_job_fails'])
  const log = readFileSync(r.k.log, 'utf8')
  assert.ok(log.includes('rerunning 1 failed') && log.includes('$ cargo test --doc'))   // the doctests still run
})

test('runCargo: a test that fails twice goes on to the fix session', (t) => {
  const r = rerunWith(t, 1)
  assert.deepEqual(r.bad, ['test', 'prw::jobs a_job_fails'])
  assert.deepEqual(r.flakes, [])
})

test('runCargo: each step line carries the clock time and each step ends with how long it took', (t) => {
  const k = standIn(t, 'nothing')
  runCargo(k.fix, k.log, k.cargo)
  const lines = readFileSync(k.log, 'utf8').split('\n')
  const starts = lines.filter((l) => l.startsWith('$ cargo '))
  assert.equal(starts.length, 4)   // fmt, clippy, nextest, doctests
  assert.ok(starts.every((l) => /\(\d\d:\d\d:\d\d\)$/.test(l)))
  assert.ok(starts[2].startsWith('$ cargo nextest run --no-fail-fast ('))
  assert.equal(lines.filter((l) => /^took (\d+m )?\d+s$/.test(l)).length, 4)
})

test('took: seconds under a minute, minutes and seconds above', () => {
  assert.equal(took(0), 'took 0s')
  assert.equal(took(59_400), 'took 59s')
  assert.equal(took(192_000), 'took 3m 12s')
})

test('the cargo note says a push is released at once, with CHANGELOG lines under Unreleased, and every Rust lane has it', () => {
  assert.ok(!CARGO_NOTE.includes('not released') && !CARGO_NOTE.includes('only the item named'))
  assert.ok(CARGO_NOTE.includes('released at once') && CARGO_NOTE.includes('## Unreleased') && CARGO_NOTE.includes('linux-test'))
  assert.ok(REFACTOR_NOTE.endsWith(CARGO_NOTE))
})

test('the Refactor note asks for a number and no change of behaviour', () => {
  assert.ok(REFACTOR_NOTE.includes('names its gain as a number') && REFACTOR_NOTE.includes('changes no behaviour'))
})

test('runCargo: cargo runs at the root when its Cargo.toml has [workspace], else in rust/', (t) => {
  const k = standIn(t, 'nothing', 'echo "in $(pwd -P)"\n')
  runCargo(k.fix, k.log, k.cargo)
  assert.ok(readFileSync(k.log, 'utf8').includes(`in ${realpathSync(join(k.fix, 'rust'))}`), 'rust/ without a root workspace')
  writeFileSync(join(k.fix, 'Cargo.toml'), '[workspace]\nmembers = ["crates/*"]\n')
  runCargo(k.fix, k.log, k.cargo)
  assert.ok(readFileSync(k.log, 'utf8').includes(`in ${realpathSync(k.fix)}\n`), 'the root with one')
})

test('a change under crates/ or at the root Cargo files starts the check', () => {
  for (const f of ['crates/core/src/lib.rs', 'Cargo.toml', 'Cargo.lock']) assert.ok(RUST.test(f), f)
  for (const f of ['dev/Cargo.toml', 'README.md']) assert.ok(!RUST.test(f), f)
})

test('nextestFilter and namesOf round trip for lib, integration and bin ids; aloneOf runs one test', () => {
  for (const name of ['prw-core::a::b', 'prw::testsuite::m::t', 'prw::bin/prw::t']) {
    assert.deepEqual(namesOf(`Alone: \`${aloneOf(name)}\`. And ${aloneOf(name)} again.`), [name])
  }
  assert.equal(nextestFilter('prw-core::t'), 'package(=prw-core) & (test(=t))')
  assert.equal(nextestFilter('prw::testsuite::m::t'),
    'package(=prw) & (test(=testsuite::m::t) | test(=m::t))')
})

test('nextestFailures names each failed test with the line after its panic; ranOf reads the Summary', () => {
  const log = [
    '        PASS [   0.082s] (170/316) prw::testsuite switch_app::ok',
    '        FAIL [   5.850s] (172/316) prw::testsuite status_sessions::the_x',
    '  stderr ───',
    '',
    "    thread 'status_sessions::the_x' (3) panicked at prw/tests/testsuite/status_sessions.rs:72:5:",
    '    assertion `left == right` failed',
    '        FAIL [   1.0s] (173/316) prw-core a::b',
    '    nothing here',
    '     Summary [ 197.9s] 925 tests run: 925 passed, 10 skipped',
  ].join('\n')
  assert.deepEqual(nextestFailures(log), [
    'FAIL prw::testsuite::status_sessions::the_x: assertion `left == right` failed',
    'FAIL prw-core::a::b: (no error line)'])
  assert.equal(ranOf(log), 925)
  assert.equal(ranOf('nothing'), null)
})

test('the cargo lock wait is said before the tests, and runs cargo tests only once it is held', () => {
  const w = world(['crates/prw/src/main.rs'])
  cargoCheck(w, SHA)
  const at = (t) => w.said.findIndex((l) => l.includes(t))
  assert.ok(at('abcdef1 runs cargo') >= 0)
  assert.ok(at('abcdef1 waits for the cargo lock') > at('abcdef1 runs cargo'))
  assert.ok(at('abcdef1 runs cargo tests') > at('abcdef1 waits for the cargo lock'))
})
