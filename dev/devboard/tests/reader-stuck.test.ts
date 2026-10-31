// The reader's Stuck rows, from boards, log
// lines and folders made up here (the port of test_boardstate.py): nothing real is read, no session is touched.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, DoctorLane } from '../hooks/model.ts'
import { stuck } from '../hooks/reader/stuck.ts'

// A board read: the runner running, the watchdog with no doctor used, and <more>
const board = (more: Partial<BoardData>): BoardData => ({
  now: '', inbox: [], runner: { running: true }, watchdog: { running: true, doctors: 0, doctors_max: 3, last: '' }, ...more })

// The tests job used its 3 doctors at 05:09, 07:27 and 11:00
const TESTS: DoctorLane = { lane: 'tests', name: 'tests job', used: 3, free: '17:09', down: false }

test("the runner stopped, a failed test and a lane out of doctors that is down come first, in red", () => {
  const d = board({
    runner: { running: false, stopped: { time: '00:37', why: 'the build session did not finish', item: 'x' } },
    watchdog: { running: true, doctors: 3, doctors_max: 3, last: '', full: [{ ...TESTS, down: true }] },
    failing: [{ test: 'test_pages.Pages.test_x', error: 'AssertionError: 1 != 0' }], testing: null })
  const rows = stuck(d)
  expect(rows.map((r) => r.tone)).toEqual(['error', 'error', 'error'])
  expect(rows.map((r) => r.what)).toEqual(['runner stopped: the build session did not finish', 'test_x failed: AssertionError: 1 != 0',
    'tests job: 3 of 3 doctors used, next free at 17:09'])
})

test('a lane out of doctors: amber while it runs, red while it is down, one line a lane', () => {
  const out = (...full: DoctorLane[]) => stuck(board({ watchdog: { running: true, doctors: 3, doctors_max: 3, last: '', full } }))
  expect(out(TESTS).map((r) => [r.tone, r.what])).toEqual([['warning', 'tests job: 3 of 3 doctors used, next free at 17:09']])
  expect(out({ ...TESTS, down: true }).map((r) => r.tone)).toEqual(['error'])
  const bugs = { lane: 'bugs', name: 'bug runner', used: 3, free: '19:40', down: true }
  expect(out(TESTS, bugs).map((r) => [r.key, r.tone, r.what])).toEqual([
    ['doctors:bugs:19:40', 'error', 'bug runner: 3 of 3 doctors used, next free at 19:40'],
    ['doctors:tests:17:09', 'warning', 'tests job: 3 of 3 doctors used, next free at 17:09']])
})

test('a Rust runner that stopped is a red row; off with items waiting, an amber one', () => {
  const stopped = { time: '01:40', why: 'the build session did not finish', item: 'x' }
  const rows = (runner: object, count = 2) => stuck(board({ rust: { runner, queue: { next: [], count } } as never }))
  expect(rows({ running: false, state: 'stopped', stopped }).map((r) => [r.key, r.tone, r.what]))
    .toEqual([['rust-stopped:01:40:x', 'error', 'Rust runner stopped: the build session did not finish']])
  expect(rows({ running: false, state: 'off', stopped: null }).map((r) => [r.key, r.tone, r.what]))
    .toEqual([['rust-off', 'warning', '2 Rust items wait: the Rust runner is not running']])
  expect(rows({ running: false, state: 'off', stopped: null }, 1)[0]!.what).toBe('1 Rust item wait: the Rust runner is not running')
  const bugs = stuck(board({ bugs: { runner: { running: false, state: 'off', stopped: null }, queue: { next: [], count: 1 } } as never }))
  expect(bugs.map((r) => r.key)).toEqual(['bugs-off'])
})

test('stopped by you: no row for the watchdog or a bug runner that ended', () => {
  const d = board({
    runner: { running: true, stopped: null }, watchdog: { running: false, doctors: 0, doctors_max: 3, last: '' },
    bugs: { runner: { running: false, state: 'off', stopped: null }, queue: { next: [], count: 2 } }, failing: [], testing: null,
    stop: { how: 'after', since: '18:02', waits: 'the runner, on their items', ended: '' } })
  expect(stuck(d)).toEqual([])
  expect(stuck({ ...d, stop: null }).map((r) => r.key)).toEqual(['bugs-off', 'watchdog-off'])     // not stopped
})
