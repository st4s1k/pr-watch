// The watchdog's doctors as the reader sees them (reader/doctors.ts): the lane with most, each lane that used all 3
// with when one is free again, and whether that lane is down (gone or stuck, as the watchdog sees it), from tries
// lane files, tmux panes, processes and log lines made up here: nothing real is read or run.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, DoctorLane } from '../hooks/model.ts'
import { doctors, down } from '../hooks/reader/doctors.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { HAND } from '../hooks/reader/watchlanes.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { freeAt, recent } from '../hooks/reader/tries.ts'
import { at, fakeIo, STATE, type World } from './world.ts'

const NOW = new Date(2026, 9, 8, 12, 0)
const DAY = '2026-10-08'
const secs = (h: number, m: number, day = 8) => new Date(2026, 9, day, h, m).getTime() / 1000
const lines = (...times: number[]) => times.map((t) => t + '\n').join('')
const tries = (...times: number[]) => JSON.stringify({ tries: lines(...times) })   // a lane's file

// The tests job used its 3 (05:09, 07:27, 11:00), the runner its 3, the bug runner 2 (one more 13 h ago)
const TRIES = {
  [STATE + '/lane-tests.json']: tries(secs(5, 9), secs(7, 27), secs(11, 0)),
  [STATE + '/lane-bugs.json']: tries(secs(23, 0, 7), secs(8, 0), secs(9, 0)),
  [STATE + '/lane-queue.json']: tries(secs(6, 0), secs(8, 30), secs(10, 0)),
}

const TESTS: DoctorLane = { lane: 'tests', name: 'tests job', used: 3, free: '17:09', down: false }
const RUNNER: DoctorLane = { lane: 'runner', name: 'runner', used: 3, free: '18:00', down: false }
const byLane = (full: DoctorLane[]) => [...full].sort((a, b) => a.lane.localeCompare(b.lane))

test('two lanes at 3 of 3: each named, free again 12 h after its oldest try; a lane under 3 is no line', async () => {
  const io = fakeIo({ files: TRIES, now: NOW })
  const { most, full } = await doctors(io, filesOf(io))
  expect(most).toBe(3)
  expect(byLane(full)).toEqual([RUNNER, TESTS])                              // the runner's file has no key
})

test('the line goes when a try ages out: the oldest 12 h ago leaves 2 of 3; a lane not known yet is named by its key', async () => {
  const io = fakeIo({ files: { [STATE + '/lane-tests.json']: tries(secs(23, 59, 7), secs(7, 27), secs(11, 0)),
    [STATE + '/lane-new.json']: tries(secs(6, 0), secs(8, 30), secs(10, 0)) }, now: NOW })
  expect(await doctors(io, filesOf(io))).toEqual({ most: 3, full: [{ ...RUNNER, lane: 'new', name: 'new' }] })
})

test('four tries in 12 h: free again once two of them aged out', () => {
  const times = recent(lines(secs(11, 0), secs(5, 9), secs(9, 0), secs(7, 27)), secs(12, 0))
  expect(times).toEqual([secs(5, 9), secs(7, 27), secs(9, 0), secs(11, 0)])        // oldest first
  expect(freeAt(times, 3)).toBe(secs(19, 27))
})

// A board read with <full> out of doctors, and <more>
const board = (full: DoctorLane[], more: Partial<BoardData> = {}): BoardData => ({ now: '12:00', inbox: [],
  runner: { running: true }, watchdog: { running: true, doctors: 3, doctors_max: 3, last: '', full: full.map((l) => ({ ...l })) }, ...more })

// The lanes' tmux panes: <up> the sessions that run
const panes = (...up: string[]) => (argv: string[]) => (argv[0] === 'tmux' && up.includes(argv[3]!) ? '4242\n' : undefined)

// Whether each lane of <d> is down in a world of <w>, with queue.log's <log> and the processes <table>
async function downs(d: BoardData, w: World, log: string[] = [], table: Proc[] = []) {
  const io = fakeIo({ now: NOW, ...w })
  await down(io, filesOf(io), d, table, log, [])
  return (d.watchdog.full ?? []).map((l) => [l.lane, l.down])
}

// The tests job's suite on v1.116.1 since <hm>, the last one 40 min
const suite = (hm: string) => [at('06:00', '  suite abc1234: ALL CHECKS PASSED (900 tests) · 40 min', DAY),
  at(hm, 'tests v1.116.1: the full suite, beside the builds', DAY)]

test('tests at 3 of 3 and running: not down; its tmux session gone: down, unless you turned it off or it restarts', async () => {
  expect(await downs(board([TESTS]), { runs: panes('pr-watch-tests') }, suite('11:30'))).toEqual([['tests', false]])
  expect(await downs(board([TESTS]), { runs: panes() })).toEqual([['tests', true]])
  expect(await downs(board([TESTS]), { runs: panes(), files: { [STATE + '/.off-pr-watch-tests']: '' } })).toEqual([['tests', false]])
  expect(await downs(board([TESTS]), { runs: panes(), files: { [STATE + '/.restart-pr-watch-tests']: '' } })).toEqual([['tests', false]])
  const stop = { how: 'now', since: '11:00', waits: '', ended: '11:01' }
  expect(await downs(board([TESTS], { stop }), { runs: panes() })).toEqual([['tests', false]])     // stopped by you
})

test('a suite cut by your stop-tests is no stuck lane: only a lane that runs is stuck', async () => {
  const off = { runs: panes(), files: { [STATE + '/.off-pr-watch-tests']: '' } }
  expect(await downs(board([TESTS]), off, suite('08:00'))).toEqual([['tests', false]])
  expect(await downs(board([TESTS]), { runs: panes('pr-watch-tests') }, suite('08:00'))).toEqual([['tests', true]])   // 4 h, usually 40 min
})

test('the errors loop at 3 of 3: down while its triage is stuck, not while the sessions are held', async () => {
  const errors = { lane: 'errors', name: 'errors loop', used: 3, free: '19:00', down: false }
  const triage = [at('11:00', 'errors: 2 new: a, b', DAY)]
  expect(await downs(board([errors]), { runs: panes('pr-watch-errors') }, triage)).toEqual([['errors', true]])
  const pause = { by: 'you', since: '10:59', waiting_for: [] }
  expect(await downs(board([errors], { pause }), { runs: panes('pr-watch-errors') }, triage)).toEqual([['errors', false]])
})

test('a runner at 3 of 3 paused by you (its own Pause or the top line\'s) is not down: no doctor comes until Resume', async () => {
  const you = { by: 'you', since: '10:59', waiting_for: [] }
  expect(await downs(board([RUNNER]), { runs: panes() })).toEqual([['runner', true]])
  expect(await downs(board([RUNNER], { lane_pauses: { queue: '10:59' } }), { runs: panes() })).toEqual([['runner', false]])
  expect(await downs(board([RUNNER], { pause: you }), { runs: panes() })).toEqual([['runner', false]])
  expect(await downs(board([RUNNER], { lane_pauses: { bugs: '10:59' } }), { runs: panes() })).toEqual([['runner', true]])
})

test('a runner gone while a step by hand runs is not down; a loop gone then is', async () => {
  const push: Proc = { pid: '777', ppid: '1', secs: 60, command: '/bin/bash /x/run-queue.sh push abc1234' }
  expect(await downs(board([RUNNER, TESTS]), { runs: panes() }, [], [push])).toEqual([['runner', false], ['tests', true]])
  expect(await downs(board([RUNNER]), { runs: panes() })).toEqual([['runner', true]])
})

test('a session whose prompt names a step by hand is none; bash running it by any path is one', () => {
  const hand = new RegExp(HAND)
  expect(hand.test('claude -p # Who does what ... run it with run-queue.sh push <sha> ...')).toBe(false)
  expect(hand.test('/bin/zsh -c eval \'~/code/pr-watch/dev/run-queue.sh push abc\'')).toBe(false)
  const steps = ['/bin/bash /x/run-queue.sh push abc1234', '/bin/bash ./run-queue.sh park abc why',
    'bash run-queue.sh fix', '/bin/bash /x/run-queue.sh ship']
  for (const step of steps) expect(hand.test(step)).toBe(true)
  expect(hand.test('/bin/bash /x/run-queue.sh pushes')).toBe(false)
})

test('a runner gone on your STOP or an empty queue is not down; one gone on a stop of its own is', async () => {
  const gone = (line: string) => downs(board([RUNNER]), { runs: panes() }, [at('11:00', line, DAY)])
  expect(await gone('stopped (STOP file)')).toEqual([['runner', false]])
  expect(await gone('the queue is empty: done')).toEqual([['runner', false]])
  expect(await gone('stopping: the suite failed twice')).toEqual([['runner', true]])
})
