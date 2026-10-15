// The reader's tests job, from state files and log lines made up here: its runs apart from the items' lines, running,
// passed, idle, failed with what it queued, the lines that end a run with no bug line, the log alone, and off.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { block, parse, suiteMinutes, words } from '../hooks/reader/testsjob.ts'

const NOW = new Date(2026, 9, 6, 2, 10)
const ITEMS = [                                       // an item's lines, as the runner writes them since 2026-10-06
  '2026-10-06 00:00   suite a78a35e: ALL CHECKS PASSED (Ran 1179 tests in 2194.884s OK ) · 36 min',   // an item's, before
  '2026-10-06 00:40 start: The next item (while the item before is tested)',
  '2026-10-06 01:10   build session: READY 4a37ba8aaaa The next item · 2.00 M units since 2026-10-05T21:40:00Z (90 replies)',
  '2026-10-06 01:10   4a37ba8 parses (the tests job tests its release)',
  '2026-10-06 01:10   pushed 4a37ba8 to main',
  '2026-10-06 01:14   released v1.77.1',
]
const PASSED = [
  '2026-10-06 00:41 tests v1.77.0: the full suite, beside the builds',
  '2026-10-06 01:19   suite 91b411f: ALL CHECKS PASSED (Ran 1190 tests in 2280.1s OK ) · 38 min',
  '2026-10-06 01:19 tests v1.77.0: passed',
]
const FAILED = [
  '2026-10-06 01:20 tests v1.77.1: the full suite, beside the builds',
  '2026-10-06 02:01   suite 5d6e7f8 (41 min): failed test_pages.Pages test_x.A - rerunning 3 alone',
  '2026-10-06 02:01     FAIL test_pages.Pages.test_one: AssertionError: 1 != 0',
  "2026-10-06 02:01     ERROR test_x.A.test_two: KeyError: 'a'",
  '2026-10-06 02:01     FAIL test_x.A.test_three: AssertionError: never true',
  '2026-10-06 02:05   rerun failed too (see sessions/suite-5d6e7f8.log.rerun)',
  '2026-10-06 02:05     FAIL test_pages.Pages.test_one: AssertionError: 1 != 0 alone',
  "2026-10-06 02:05     ERROR test_x.A.test_two: KeyError: 'a'",
  "2026-10-06 02:05   tests v1.77.1: test_pages.Pages.test_one: place 3 of 40: after 'x', before 'y'",
  '2026-10-06 02:05   tests v1.77.1: test_x.A.test_two already queued',
]
const FLAKY = [
  '2026-10-06 01:20 tests v1.77.1: the full suite, beside the builds',
  '2026-10-06 02:01   suite 5d6e7f8 (41 min): failed test_x.A - rerunning 1 alone',
  '2026-10-06 02:01     FAIL test_x.A.test_three: AssertionError: never true',
  '2026-10-06 02:03   rerun passed: flakes under load',
  "2026-10-06 02:03   flaky test_three: place 1 of 40: after '(top)', before 'One reader'",
  '2026-10-06 02:03 tests v1.77.1: passed',
]
const iso = (hm: string) => '2026-10-06T' + hm + ':00'

test("the job's lines are named apart from the items', even when they interleave", () => {
  const log = [...ITEMS.slice(0, 2), PASSED[0]!, ...ITEMS.slice(2), ...PASSED.slice(1)]
  const { runs, job } = parse(log)
  expect(log.filter((_, i) => !job.has(i))).toEqual(ITEMS)                          // the item's old suite stays an item's
  expect(runs.map((r) => [r.tag, r.state, r.minutes, r.tests])).toEqual([['v1.77.0', 'passed', 38, 1190]])
})

test('"no checkout" ends a run left open, "failed; vY is out" its own: neither runs a suite after', () => {
  const killed = ['2026-10-09 04:30 tests v1.126.0: the full suite, beside the builds',
    "2026-10-09 05:21 tests v1.126.0: no checkout, trying again: fatal: Unable to create 'x/index.lock': File exists.",
    '2026-10-09 05:40 tests v1.126.0: removed an index.lock of 53 min in ../pr-watch-work/test that no git held']
  const one = parse([...ITEMS, ...killed])
  expect(one.runs.map((r) => [r.tag, r.state, r.open, r.end?.getHours()])).toEqual([['v1.126.0', 'idle', false, 5]])
  expect([...one.job].map((i) => [...ITEMS, ...killed][i])).toEqual(killed)
  const newer = [...FAILED.slice(0, 6), '2026-10-06 02:05 tests v1.77.1: failed; v1.77.2 is out already: its run queues what still fails']
  const two = parse(newer)
  expect(two.runs.map((r) => [r.tag, r.state, r.open])).toEqual([['v1.77.1', 'failed', false]])
  expect(two.job.size).toBe(newer.length)
})

test("the tests job's own Pause ends a run left open; its lines and Resume's are the job's, not an item's", () => {
  const paused = ['2026-10-15 03:10 tests v1.172.10: the full suite, beside the builds',
    '2026-10-15 03:18 tests: paused by you: the suite running now ends; at Resume the newest release is tested',
    '2026-10-15 07:30 tests: resume pressed', '2026-10-15 07:31 tests: stopped by you']
  const { runs, job } = parse([...ITEMS, ...paused])
  expect(runs.map((r) => [r.tag, r.state, r.open, r.end?.getHours()])).toEqual([['v1.172.10', 'idle', false, 3]])
  expect([...job].map((i) => [...ITEMS, ...paused][i])).toEqual(paused)
})

test('a failed run has its tests, their errors, what it queued and what was queued already', () => {
  const { runs, job } = parse([...ITEMS, ...FAILED])
  const r = runs[runs.length - 1]!
  expect([r.state, r.rerun, r.minutes]).toEqual(['failed', 'failed', 41])
  expect(r.queued).toEqual(['test_pages.Pages.test_one'])
  expect(r.already).toEqual(['test_x.A.test_two'])
  expect(r.errors['test_pages.Pages.test_one']).toBe('AssertionError: 1 != 0 alone')    // the rerun's words
  expect(job.size).toBe(FAILED.length)
})

test('a test queue-add.py refused, or that broke it, is not queued', () => {
  const refused = ["2026-10-06 02:05   tests v1.77.1: test_pages.Pages.test_one: not queued: its bold title has no closing **",
    '2026-10-06 02:05   tests v1.77.1: test_x.A.test_two: Traceback (most recent call last):',
    '2026-10-06 02:05   tests v1.77.1: test_x.A.test_three: scrubbed 1 personal or company string (tests/run.sh\'s check)',
    "2026-10-06 02:05   tests v1.77.1: test_x.A.test_four: bugs place 2 of 5: after 'x', before 'y'"]
  const r = parse([...FAILED.slice(0, 8), ...refused]).runs.at(-1)!
  expect(r.queued).toEqual(['test_x.A.test_three', 'test_x.A.test_four'])
})

test('a rerun that passes is a pass, with its flakes', () => {
  const r = parse(FLAKY).runs.at(-1)!
  expect([r.state, r.rerun, r.flaky]).toEqual(['passed', 'passed', ['test_three']])
})

test('the last full suite gives the expected minutes', () => {
  expect(suiteMinutes(ITEMS)).toBe(36)
  expect(suiteMinutes([...ITEMS, ...PASSED])).toBe(38)
  expect(suiteMinutes([...ITEMS, ...PASSED, ...FAILED])).toBe(41)
})

test('running says its minutes of the last full suite and when it ends', () => {
  const state = { state: 'running', tag: 'v1.77.1', since: iso('01:58'), at: iso('01:58'), failed: [], queued: [] }
  const b = block(state, [...ITEMS, ...PASSED, FAILED[0]!], NOW, true, { failed: 1 }, 'v1.77.2')
  expect([b.state, b.tag, b.minutes, b.expected, b.ends, b.failing_now, b.next]).toEqual(['running', 'v1.77.1', 12, 38, '02:36', 1, 'v1.77.2'])
  expect(Math.abs(b.fraction! - 12 / 38) < 1e-9).toBe(true)
  expect(words(b)).toEqual(['v1.77.1, full suite · 12 of ~38 min · ends about 02:36', '1 failed so far (rerun alone at the end)', 'v1.77.2 is next'])
})

test('passed, and then idle, keep the last result', () => {
  const state = { state: 'passed', tag: 'v1.77.0', since: iso('00:41'), at: iso('01:19'), minutes: 38, failed: [], queued: [],
    lastDone: { tag: 'v1.77.0', state: 'passed', at: iso('01:19') } }
  const b = block(state, [...ITEMS, ...PASSED], NOW, true, {}, 'v1.77.0')
  expect([b.state, b.result, b.at, b.minutes, b.tests]).toEqual(['passed', 'passed', '01:19', 38, 1190])
  expect(words(b)).toEqual(['v1.77.0 passed (38 min, 01:19)'])
  const idle = block({ ...state, state: 'idle', at: iso('02:09') }, [...ITEMS, ...PASSED], NOW, true, {}, 'v1.77.0')
  expect([idle.state, idle.result, idle.at]).toEqual(['idle', 'passed', '01:19'])
  expect(words(idle)).toEqual(['waits for the next release', 'last: v1.77.0 passed (38 min, 01:19)'])
})

test('failed names its tests and which were queued', () => {
  const state = { state: 'failed', tag: 'v1.77.1', since: iso('01:20'), at: iso('02:05'), minutes: 45,
    failed: ['test_pages.Pages.test_one', 'test_x.A.test_two'], queued: ['test_pages.Pages.test_one'],
    lastDone: { tag: 'v1.77.1', state: 'failed', at: iso('02:05') } }
  const b = block(state, [...ITEMS, ...FAILED], NOW, true, {}, 'v1.77.1')
  expect(b.failed.map((f) => [f.test, f.queued, f.already, f.error])).toEqual([
    ['test_pages.Pages.test_one', true, false, 'AssertionError: 1 != 0 alone'], ['test_x.A.test_two', false, true, "KeyError: 'a'"]])
  expect(words(b)).toEqual(['v1.77.1 failed (45 min, 02:05): test_one, test_two; 1 queued as bug item; 1 already queued'])
})

test('with no state file the log says it', () => {
  const b = block(undefined, [...ITEMS, ...FAILED], NOW, true, {}, 'v1.77.1')
  expect([b.state, b.tag, b.result, b.minutes, b.queued]).toEqual(['failed', 'v1.77.1', 'failed', 41, 1])
  expect(block(undefined, ITEMS, NOW, true, {}, 'v1.77.1').state).toBe('idle')
})

test('not running is off, with its last result or where it stopped', () => {
  const state = { state: 'idle', tag: 'v1.77.0', minutes: 38, lastDone: { tag: 'v1.77.0', state: 'passed', at: iso('01:19') } }
  const b = block(state, [...ITEMS, ...PASSED], NOW, false, {}, 'v1.77.1')
  expect([b.state, b.result, b.next]).toEqual(['off', 'passed', 'v1.77.1'])
  expect(words(b)).toEqual(['not running: new releases go untested (start it with run-queue.sh start)', 'last: v1.77.0 passed (38 min, 01:19)',
    'v1.77.1 is next'])
  const mid = block({ state: 'running', tag: 'v1.77.1', since: iso('01:20') }, ITEMS, NOW, false, {}, 'v1.77.1')
  expect([mid.state, mid.stopped]).toEqual(['off', true])
  expect(words(mid)).toContain('it stopped during v1.77.1')
})
