// The reader's Stuck rows, what each item cost and which sessions count as pr-watch's development, from boards, log
// lines and folders made up here (the port of test_boardstate.py): nothing real is read, no session is touched.
import { expect, test } from 'claude-code/testing'
import type { BoardData } from '../hooks/model.ts'
import { related } from '../hooks/reader/sessions.ts'
import { costs, stuck } from '../hooks/reader/stuck.ts'
import { fakeIo, WS } from './world.ts'

const NOW = new Date(2026, 9, 5, 12, 40)

// A board read: the runner running, the watchdog with no doctor used, and <more>
const board = (more: Partial<BoardData>): BoardData => ({
  now: '', inbox: [], runner: { running: true }, watchdog: { running: true, doctors: 0, doctors_max: 3, last: '' }, ...more })

// What `git show` prints for these commits: "<sha7>\t<sha>\t<subject>" a line, the ones it knows
const shown = (subjects: Record<string, string>) => (argv: string[]) =>
  argv[3] === 'show' ? argv.slice(6).filter((s) => s.slice(0, 7) in subjects).map((s) => `${s.slice(0, 7)}\t${s}\t${subjects[s.slice(0, 7)]}\n`).join('') : undefined

test('only sessions in the development folders are listed', async () => {
  const io = fakeIo()
  for (const folder of ['pr-watch', 'pr-watch/bin', 'pr-watch-dev', 'pr-watch-tools/devboard']) {
    expect([folder, await related(io, WS + '/' + folder)]).toEqual([folder, true])
  }
  for (const folder of ['tickets/.pr-watch/checkouts', 'tickets/.pr-watch', 'service-orders', 'tickets', 'pr-watcher', 'other/pr-watch']) {
    expect([folder, await related(io, WS + '/' + folder)]).toEqual([folder, false])    // the installed PR Watch's reviews are no development
  }
  expect(await related(io, '')).toBe(false)
})

test("the runner stopped, a failed test and the doctors used up come first, in red", () => {
  const d = board({
    runner: { running: false, stopped: { time: '00:37', why: 'the build session did not finish', item: 'x' } },
    watchdog: { running: true, doctors: 3, doctors_max: 3, last: '' },
    failing: [{ test: 'test_pages.Pages.test_x', error: 'AssertionError: 1 != 0' }], testing: null })
  const rows = stuck(d, NOW)
  expect(rows.map((r) => r.tone)).toEqual(['error', 'error', 'error'])
  expect(rows.map((r) => r.what)).toEqual(['runner stopped: the build session did not finish', 'test_x failed: AssertionError: 1 != 0',
    'the watchdog used 3 of 3 doctor sessions in 12 h'])
})

test('stopped by you: no row for the watchdog or a bug runner that ended', () => {
  const d = board({
    runner: { running: true, stopped: null }, watchdog: { running: false, doctors: 0, doctors_max: 3, last: '' },
    bugs: { runner: { running: false, state: 'off', stopped: null }, queue: { next: [], count: 2 } }, failing: [], testing: null,
    stop: { how: 'after', since: '18:02', waits: 'the runner, on their items', ended: '' } })
  expect(stuck(d, NOW)).toEqual([])
  expect(stuck({ ...d, stop: null }, NOW).map((r) => r.key)).toEqual(['bugs-off', 'watchdog-off'])     // not stopped
})

test('each item costs its build and a fix that renamed it, and the usual build is the middle one', async () => {
  const log = [
    '2026-10-04 22:11   build session: READY 1111111aaaa first (x) · 1.66 M units since 2026-10-04T19:00:00Z (80 replies)',
    '2026-10-04 23:05   suite 2222222: failed test_x',
    '2026-10-04 23:21   fix session: READY 3333333bbbb fix · 1.22 M units since 2026-10-04T20:00:00Z (32 replies)',
    '2026-10-05 11:15   build session: READY 4444444cccc second · 8.60 M units since 2026-10-05T07:32:34Z (356 replies)',
    '2026-10-05 12:33   build session: READY 5555555dddd third · 4.90 M units since 2026-10-05T09:00:00Z (200 replies)']
  const runs = shown({ '1111111': 'Old name', '2222222': 'Old name', '3333333': 'A late read no longer puts back older cards',
    '4444444': 'The tests never show a notification', '5555555': 'Third' })
  const paid = await costs(fakeIo({ runs, now: NOW }), log, '/repo')
  expect(paid.usual).toBe(4.9)
  expect(paid.by_subject['A late read no longer puts back older cards']).toBe(2.88)
  expect(paid.by_subject['The tests never show a notification']).toBe(8.6)
  expect('Old name' in paid.by_subject).toBe(false)
})

test('a fix after a check that did not parse takes the build with it', async () => {
  const log = [
    '2026-10-06 01:11   build session: READY 1111111aaaa first (x) · 1.66 M units since 2026-10-06T19:00:00Z (80 replies)',
    '2026-10-06 01:11   1111111 does not parse: bin/x.py',
    '2026-10-06 01:15   fix session: READY 3333333bbbb fix · 0.20 M units since 2026-10-06T20:00:00Z (12 replies)',
    '2026-10-06 01:15   3333333 parses (the tests job tests its release)']
  const paid = await costs(fakeIo({ runs: shown({ '1111111': 'Old name', '3333333': 'New name' }), now: NOW }), log, '/repo')
  expect(paid.by_subject).toEqual({ 'New name': 1.86 })
})
