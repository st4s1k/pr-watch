// The reader's tests job, from state files and log lines made up here: its runs apart from the items' lines, running,
// passed, idle, failed with what it queued, the lines that end a run with no bug line, the log alone, and off; a
// changed run's own lines and the kind of each run.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { parse, suiteMinutes } from '../hooks/reader/testsjob.ts'
import { fakeIo, TOOLS } from './world.ts'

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

test('a test queue-add refused, or that broke it, is not queued', () => {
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

const CHANGED = [
  "2026-10-06 02:00 tests v1.77.2: the changed files' tests (3 files since v1.77.1), beside the builds",
  '2026-10-06 02:04   changed tests 6a7b8c9: ALL CHECKS PASSED (Ran 212 tests in 230.1s OK ) · 4 min',
  '2026-10-06 02:04 tests v1.77.2: passed',
]
const CHANGED_FAILED = [
  "2026-10-06 02:00 tests v1.77.2: the changed files' tests (3 files since v1.77.1), beside the builds",
  '2026-10-06 02:04   changed tests 6a7b8c9 (4 min): failed test_x.A - rerunning 1, 4 at a time · Ran 212 tests',
  '2026-10-06 02:04     FAIL test_x.A.test_three: AssertionError: never true',
  '2026-10-06 02:05   rerun failed too (see sessions/suite-6a7b8c9.log.rerun)',
  '2026-10-06 02:05   tests v1.77.2: test_x.A.test_three already queued',
]

test("a changed run is the job's, with its count; only full suites give the expected minutes and the tests' count", () => {
  const { runs, job } = parse([...ITEMS, ...PASSED, ...CHANGED])
  expect(runs.map((r) => [r.tag, r.state, r.minutes, r.tests])).toEqual([['v1.77.0', 'passed', 38, 1190], ['v1.77.2', 'passed', 4, 212]])
  expect(job.size).toBe(PASSED.length + CHANGED.length)
  expect(suiteMinutes([...ITEMS, ...PASSED, ...CHANGED])).toBe(38)
  const failed = parse(CHANGED_FAILED).runs[0]!
  expect([failed.state, failed.tests, failed.minutes, failed.already]).toEqual(['failed', 212, 4, ['test_x.A.test_three']])
  const none = parse([CHANGED[0]!, '2026-10-06 02:00   changed tests 6a7b8c9: no test covers the changed files', CHANGED[2]!]).runs[0]!
  expect([none.state, none.tests]).toEqual(['passed', 0])
})

test('a suite a ticket session stopped ends the run idle: its lines are the job\'s, the same release runs again', () => {
  const yielded = ['2026-10-21 14:00 tests v1.220.1: the full suite, the night\'s run, beside the builds',
    '2026-10-21 14:03 tests v1.220.1: yielded: ABC-101 waits for the Mac; this release runs again after',
    '2026-10-21 14:04 tests: holds: ABC-101 waits for the Mac since 13:17', '2026-10-21 14:20 tests: goes on: no ticket waits',
    '2026-10-21 14:21 tests v1.220.1: the full suite, the night\'s run, beside the builds']
  const { runs, job } = parse(yielded)
  expect(runs.map((r) => [r.tag, r.state, r.open, r.end?.getMinutes()])).toEqual([['v1.220.1', 'idle', false, 3], ['v1.220.1', 'running', true, undefined]])
  expect(job.size).toBe(yielded.length)
})

