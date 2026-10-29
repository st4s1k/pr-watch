// A system the daily run of the three systems found red on main's head, read from queue.log's lines of the last day
// (reader/redsystems.ts; the line is runner/ts/systems.ts's, and its own test feeds this reader): one row for each
// system and sha, however many lines say it. Nothing real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { redSystems } from '../hooks/reader/redsystems.ts'

const NOW = new Date(2026, 9, 30, 9, 0)
const RED = '2026-10-30 04:12 [rust] systems a1b2c3d: fails on windows, linux'

test('a line that says two systems fail on a sha: a row for each, with the time of the line', () => {
  expect(redSystems([RED], NOW)).toEqual([{ system: 'windows', sha: 'a1b2c3d', time: '2026-10-30 04:12' },
    { system: 'linux', sha: 'a1b2c3d', time: '2026-10-30 04:12' }])
})

test('the same system on the same sha again is one row; the same system on another sha is another', () => {
  const log = [RED, '2026-10-30 05:00 [rust] systems a1b2c3d: fails on windows', '2026-10-30 06:00 [rust] systems f9e8d7c: fails on windows']
  expect(redSystems(log, NOW).map((r) => [r.system, r.sha])).toEqual([['windows', 'a1b2c3d'], ['linux', 'a1b2c3d'], ['windows', 'f9e8d7c']])
})

test('only the last day: a line from 24 h and a minute ago is no news, one from 23 h 59 min ago is', () => {
  expect(redSystems(['2026-10-29 08:59 [rust] systems a1b2c3d: fails on windows'], NOW)).toEqual([])
  expect(redSystems(['2026-10-29 09:01 [rust] systems a1b2c3d: fails on windows'], NOW).length).toBe(1)
})

test("the run's other lines are no row: started, green, silent, a failing cargo, another lane's words", () => {
  const log = ['2026-10-30 04:00 [rust] systems a1b2c3d: runs on windows, linux, macos',
    '2026-10-30 04:12 [rust] systems a1b2c3d: no answer from linux (log /x/systems-a1b2c3d.log)',
    '2026-10-30 04:13 [rust] systems a1b2c3d: windows, linux, macos green',
    '2026-10-30 04:14 tests v1.2.3: x fails on windows',
    '2026-10-30 04:15 [rust]   a1b2c3d fails cargo: fmt',
    'systems a1b2c3d: fails on windows']                                     // no time: none
  expect(redSystems(log, NOW)).toEqual([])
})

test('the same line from a hand run, without the lane tag, is read too', () => {
  expect(redSystems(['2026-10-30 04:12 systems a1b2c3d: fails on macos'], NOW)).toEqual([{ system: 'macos', sha: 'a1b2c3d', time: '2026-10-30 04:12' }])
})
