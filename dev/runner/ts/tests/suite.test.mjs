// The tests job's suite (runner/ts/suite.ts) on a made-up world: passed with its minutes, a changed run's own crates (none:
// passed, nothing run), a run or a rerun the Mac slept through, a build error, the failed tests rerun by name 4 at a
// time, a rerun that passed (the flakes), one that ran nothing, one that failed too. The checkout before it:
// checkout.test.mjs. The bash side, node, git and a fake cargo: testsreal.test.mjs. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { JOBS, suite } from '../suite.ts'
import { WAITS } from './mackit.mjs'

const SHA = 'abc1234def5678'
const LOG = '/s/suite-abc1234.log'
const SUMMARY = (n, bad = 0) => `     Summary [  50.0s] ${n} tests run: ${n - bad} passed, ${bad} failed, 0 skipped`
const PASSED = { status: 0, lines: [SUMMARY(900)] }
const fail = (name) => [`        FAIL [   1.0s] (1/9) ${name}`, "    thread 'x' (1) panicked at a.rs:1:1:", '    boom: 1 != 2']
// A full run: one test failed
const FAILED = { status: 100, lines: [...fail('prw-core a::b'), SUMMARY(900, 1)] }
const NAME = 'prw-core::a::b'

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
    run: (packages, names, jobs, log) => {
      w.ran.push(`run ${jobs} ${log} ${packages ? '-p ' + packages.join(',') : 'all'} ${names.join(' ')}`.trim())
      clock += minutes * 60
      return runs.shift() ?? PASSED
    },
    seconds: () => clock,
    slept: () => sleeps.shift() ?? 0,
  }
  return w
}

test('a suite that passes says its count and its minutes', async () => {
  const w = world()
  assert.deepEqual(await suite(w, SHA), { end: 'passed', log: LOG, failed: [] })
  assert.deepEqual(w.ran, [`run 4 ${LOG} all`])
  assert.deepEqual(w.said, ['  suite abc1234: ALL CHECKS PASSED (Ran 900 tests) · 12 min'])
})

test("a changed run names its own crates, under its own label; the full suite's estimate is not its", async () => {
  const w = world()
  const plan = { kind: 'changed', packages: ['prw', 'prw-cards'], said: '' }
  assert.equal((await suite(w, SHA, plan)).end, 'passed')
  assert.deepEqual(w.ran, [`run 4 ${LOG} -p prw,prw-cards`])
  assert.deepEqual(w.said, ['  changed tests abc1234: ALL CHECKS PASSED (Ran 900 tests) · 12 min'])
  const failed = world({ runs: [FAILED] })
  await suite(failed, SHA, plan)
  assert.equal(failed.said[0], '  changed tests abc1234 (12 min): failed prw-core - rerunning 1, 4 at a time · Ran 900 tests')
})

test('a changed run no crate covers: passed, nothing run', async () => {
  const w = world()
  assert.deepEqual(await suite(w, SHA, { kind: 'changed', packages: [], said: '' }), { end: 'passed', log: LOG, failed: [] })
  assert.deepEqual([w.ran, w.said], [[], ['  changed tests abc1234: no test covers the changed files']])
})

test("the night's run is the whole workspace", async () => {
  const w = world()
  await suite(w, SHA, { kind: 'nightly', packages: null, said: '' })
  assert.deepEqual(w.ran, [`run 4 ${LOG} all`])
})

test('a run the Mac slept through more than a minute does not count; a minute does', async () => {
  const w = world({ runs: [FAILED], slept: [100, 161] })
  assert.deepEqual(await suite(w, SHA), { end: 'slept', log: LOG, failed: [] })
  assert.deepEqual(w.said, ['  suite abc1234: the Mac slept during the run: it does not count, run again'])
  const minute = world({ runs: [FAILED], slept: [100, 160] })
  assert.equal((await suite(minute, SHA)).end, 'passed')                 // its rerun passed
})

test('a rerun the Mac slept through more than a minute does not count either: no flake, no failure, run again', async () => {
  const again = { status: 100, lines: [...fail('prw-core a::b'), SUMMARY(1, 1)] }
  const w = world({ runs: [FAILED, again], slept: [100, 100, 161] })
  assert.deepEqual(await suite(w, SHA), { end: 'slept', log: LOG, failed: [] })
  assert.equal(w.said.at(-1), '  suite abc1234: the Mac slept during the rerun: it does not count, run again')
  assert.deepEqual(w.added, [])
  const minute = world({ runs: [FAILED, again], slept: [100, 100, 160] })
  assert.equal((await suite(minute, SHA)).end, 'failed')
})

test('a build error and no failed test: FAIL cargo with its first error line, no rerun', async () => {
  const w = world({ runs: [{ status: 101, lines: ['   Compiling prw', 'error[E0432]: unresolved import', ' --> a.rs'] }] })
  assert.deepEqual(await suite(w, SHA), { end: 'failed', log: LOG, failed: ['FAIL cargo: error[E0432]: unresolved import'] })
  assert.deepEqual(w.said, [`  suite abc1234: error[E0432]: unresolved import (see ${LOG})`])
  assert.equal(w.ran.length, 1)
})

test('the failed tests rerun by name, 4 at a time; passed then, they are flakes', async () => {
  const w = world({ runs: [FAILED, PASSED] })
  assert.deepEqual(await suite(w, SHA), { end: 'passed', log: LOG, failed: [] })
  assert.equal(JOBS, 4)
  assert.deepEqual(w.ran, [`run 4 ${LOG} all`, `run 4 ${LOG}.rerun all ${NAME}`])
  assert.deepEqual(w.said, ['  suite abc1234 (12 min): failed prw-core - rerunning 1, 4 at a time · Ran 900 tests',
    '    FAIL prw-core::a::b: boom: 1 != 2', '  rerun passed: flakes under load', '  flaky prw-core::a::b: bugs place 1 of 1'])
  assert.equal(w.flakyText, `2026-10-07 14:41 abc1234 ${NAME}\n`)
  assert.equal(w.added.length, 1)
  assert.equal(w.added[0].title, `${NAME} passes every time.`)
})

test("a rerun that named no failure: the full run's failures stand, with what went wrong", async () => {
  const w = world({ runs: [FAILED, { status: 101, lines: ['error: could not compile ' + 'x'.repeat(100)] }] })
  assert.deepEqual(await suite(w, SHA), { end: 'failed', log: LOG, failed: ['FAIL prw-core::a::b: boom: 1 != 2'] })
  assert.equal(w.said.at(-1), `  the rerun ran no test (error: could not compile ${'x'.repeat(55)}): the full run's failures stand`)
})

test('a rerun that failed too names its own failures, and its log stands', async () => {
  const again = { status: 100, lines: [...fail('prw-core a::b'), SUMMARY(1, 1)] }
  const w = world({ runs: [FAILED, again] })
  assert.deepEqual(await suite(w, SHA), { end: 'failed', log: LOG + '.rerun', failed: ['FAIL prw-core::a::b: boom: 1 != 2'] })
  assert.deepEqual(w.said.slice(2), [`  rerun failed too (see ${LOG}.rerun)`, '    FAIL prw-core::a::b: boom: 1 != 2'])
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
