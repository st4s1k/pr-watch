// What node keeps of cargo's words (runner/ts/cargo.ts): the files that count as Rust, and nextest's output read. The cargo
// check before a push is Rust's (board-window/tests/ship.rs); the build prompts' notes are board-window/src/loops/prompts.rs.
//   node --no-warnings --test runner/ts/tests/cargo.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { aloneOf, failedTests, namesOf, nextestFailures, nextestFilter, ranOf, RUST } from '../cargo.ts'

test('failedTests: nothing named when no test failed', () => {
  assert.deepEqual(failedTests('     Summary [ 1s] 9 tests run: 9 passed\n        PASS [ 1s] ( 1/9) a b\n'), [])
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
