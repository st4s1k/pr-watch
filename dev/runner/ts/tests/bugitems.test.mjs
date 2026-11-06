// The tests job's bug items (runner/ts/bugitems.ts) on a made-up world: the failed tests as nextest names them
// (binary::test), the items' text, a test queued already, at most 8 new ones, a refused item, the flakes and flaky.log.
// The bash side, node and the real queue-add: testsreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { aloneOf } from '../cargo.ts'
import { failedOf, fileOf, flakyDays, inQueue, namesATest, queueBugs, queueFlakes } from '../bugitems.ts'
import { bugWorld } from '../world.mjs'
import { tempDir } from './tempdir.mjs'

const AT = new Date(2026, 9, 7, 14, 41)
const T = 'prw-core::store::the_x'                // a hyphenated crate's lib test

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

test('a Rust test name is read with its error; a name that is no test is not run alone', () => {
  assert.deepEqual(failedOf('FAIL prw::testsuite::s::the_x: assertion failed: a: b'),
    { test: 'prw::testsuite::s::the_x', error: 'assertion failed: a: b' })
  for (const n of ['prw-core::a', 'prw::testsuite::s::t', 'prw::bin/prw::t']) assert.ok(namesATest(n), n)
  for (const n of ['cargo', 'test_x.A.test_a', 'prw']) assert.ok(!namesATest(n), n)
  assert.equal(fileOf('prw::testsuite::s::the_x'), 'prw::testsuite::s')
})

test('a hyphenated test fails: one S item, title and alone command, named for the queue; queued again: said, not added', () => {
  const w = world()
  queueBugs(w, 'v1.2.0', 'log', [`FAIL ${T}: boom`])
  assert.deepEqual(w.added.map((i) => [i.name, i.title]), [['bug-prw-core-store-the-x', `${T} fails on v1.2.0.`]])
  assert.match(w.added[0].text, /^\*\*prw-core::store::the_x fails on v1\.2\.0\.\*\* \*\(S · bug\)\* Found by the tests job/)
  assert.ok(w.added[0].text.includes(aloneOf(T)))
  assert.deepEqual(w.steps, [`failed v1.2.0 ${T}`, `queued v1.2.0 ${T}`])
  queueBugs(w, 'v1.2.1', 'log', [`FAIL ${T}: boom`])
  assert.equal(w.added.length, 1)
  assert.equal(w.said.at(-1), `  tests v1.2.1: ${T} already queued`)
  assert.ok(!inQueue('**a::b_c fails', '**a::b fails on'))
})

test('a build error (no test) is an item that points at the log', () => {
  const w = world()
  queueBugs(w, 'v1.2.0', 'log', ['FAIL cargo: error[E0432]: unresolved import'])
  assert.equal(w.added[0].title, 'cargo fails on v1.2.0.')
  assert.match(w.added[0].text, /Alone: the tests job log\./)
})

test('two or more failures in one test binary: one item for it, M past 3', () => {
  const w = world()
  queueBugs(w, 'v1.2.0', 'log', ['FAIL prw::testsuite::s::a: one', 'FAIL prw::testsuite::s::b: two', 'FAIL prw::testsuite::t::c: three'])
  assert.deepEqual(w.added.map((i) => [i.name, i.title]), [['bug-prw-testsuite-s', 'prw::testsuite::s fails on v1.2.0: 2 tests.'],
    ['bug-prw-testsuite-t-c', 'prw::testsuite::t::c fails on v1.2.0.']])
  assert.ok(w.added[0].text.includes('`' + aloneOf('prw::testsuite::s::a') + '` (one); `' + aloneOf('prw::testsuite::s::b') + '`'))
  const m = world()
  queueBugs(m, 'v1.2.0', 'log', [1, 2, 3, 4].map((i) => `FAIL p::q::t${i}: no`))
  assert.match(m.added[0].text, /\*\(M · bug\)\*/)
  queueBugs(m, 'v1.2.1', 'log', ['FAIL p::q::t2: no'])      // the file item lists it: queued already
  assert.equal(m.added.length, 1)
})

// <n> failures, each in a binary of its own, and the queue's lines for the ones in <queued>
const name = (i) => `m${i}::k::t`
const failures = (n) => Array.from({ length: n }, (_, i) => `FAIL ${name(i)}: no`)
const queuedOf = (ids) => ids.map((i) => `1. **${name(i)} fails on v1.0.0.** *(S · bug)* Found ...`).join('\n')
const itemOf = (i) => `bug-m${i}-k-t`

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
  assert.deepEqual(w.added.map((i) => i.name), [6, 7, 8, 9, 10, 11].map(itemOf))
  assert.deepEqual(w.said.slice(0, 6), [0, 1, 2, 3, 4, 5].map((i) => `  tests v2.0.0: ${name(i)} already queued`))
  assert.ok(!w.said.some((l) => l.includes('more than')))
})

test('after 8 new: one queued already is still said, the next new one stops the run', () => {
  const w = world({ queue: queuedOf([3, 9]) })
  queueBugs(w, 'v2.0.0', 'log', failures(12))
  assert.deepEqual(w.added.map((i) => i.name), [0, 1, 2, 4, 5, 6, 7, 8].map(itemOf))
  assert.deepEqual(w.said.slice(-2), [`  tests v2.0.0: ${name(9)} already queued`,
    '  tests v2.0.0: more than 8 new failures: the rest are in log'])
  assert.ok(!w.steps.includes(`failed v2.0.0 ${name(10)}`))
})

test('an item queue-add refuses takes none of the 8 queued; each refused: the run stops at 8', () => {
  const w = world({ refuse: (item) => item.name === itemOf(0) })
  queueBugs(w, 'v2.0.0', 'log', failures(10))
  assert.equal(w.added.length, 9)
  assert.equal(w.steps.filter((s) => s.startsWith('queued')).length, 8)
  const all = world({ refuse: () => true })
  queueBugs(all, 'v2.0.0', 'log', failures(20))
  assert.equal(all.added.length, 8)
  assert.equal(all.said.at(-1), '  tests v2.0.0: 8 refused by queue-add: the rest are in log')
})

test('an item queue-add refuses is said with its reason, and not marked queued', () => {
  const w = world({ refuse: () => true })
  queueBugs(w, 'v1.2.0', 'log', [`FAIL ${T}: boom`])
  assert.deepEqual(w.said, [`  tests v1.2.0: ${T}: not queued: its bold title has no closing **`])
  assert.deepEqual(w.steps, [`failed v1.2.0 ${T}`])
})

test('a flake: a line in flaky.log and an item named for the queue; a build error is no test to name', () => {
  const w = world({ flaky: '2026-10-05 09:00 1111111 prw::t::a\n2026-10-01 08:00 2222222 prw::t::a\n2026-10-06 10:00 4444444 other::t::a\n' })
  queueFlakes(w, 'abc1234def', ['FAIL prw::t::a: boom', 'FAIL cargo: error'])
  assert.deepEqual(w.added.map((i) => [i.name, i.title]), [['flaky-prw-t-a', 'prw::t::a passes every time.']])
  assert.ok(w.added[0].text.includes(`Alone: \`${aloneOf('prw::t::a')}\`.`))
  assert.ok(w.added[0].text.endsWith('Flaky before (2026-10-01 2026-10-05): rewrite it or delete it, never retry around it.\n'))
  assert.ok(w.flakyText.endsWith('2026-10-07 14:41 abc1234 prw::t::a\n'))
  assert.deepEqual(w.steps, [])
  queueFlakes(w, 'abc1234def', ['FAIL prw::t::a: boom'])
  assert.equal(w.added.length, 1)
  assert.equal(w.said.at(-1), '  flaky prw::t::a: already queued')
})

test('the days a test was flaky before: each once, oldest first, that test only', () => {
  const log = '2026-10-05 09:00 1111111 a::x\n2026-09-30 08:00 2222222 a::x\n' +
    '2026-10-05 10:00 3333333 a::x\n2026-10-06 10:00 4444444 a::xy\n\n'
  assert.deepEqual(flakyDays(log, 'a::x'), ['2026-09-30', '2026-10-05'])
  assert.deepEqual(flakyDays('', 'a::x'), [])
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
  queueBugs(w, 'v1.2.3', 'log', ['FAIL test_pages.Card.test_a: no', 'FAIL prw::u::b: no', 'FAIL test_native.PageX.test_c: no'])
  assert.deepEqual(w.added.map((i) => i.title), ['prw::u::b fails on v1.2.3.'])
  assert.ok(w.said.includes('  tests v1.2.3: page tests not queued: test_pages.Card.test_a, test_native.PageX.test_c'))
})
