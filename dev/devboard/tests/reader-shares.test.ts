// Each runner's own use of the week: its sessions' transcripts and agents' logs, the replies from the week's start on,
// by runner (a build, fix or rebase its lane's; a doctor, triage or groom "others"), a session that goes on in the same
// session once; read a few parts a read until every session was read once, the running ones never in the way; a
// session that ended (a .pid of a process gone too) is not read again and keeps only its sums; a new week starts again,
// a reset that moved by seconds does not. And where the week starts: usage.py's calibration, moved on in whole weeks,
// or a refill.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { labelOf, laneOf } from '../hooks/reader/sessionlane.ts'
import { shares } from '../hooks/reader/shares.ts'
import { weekStart } from '../hooks/reader/weekstart.ts'
import { fakeIo, HOME, logRuns, STATE, TOOLS, type Fake } from './world.ts'

const ANSWERS = TOOLS + '/sessions'
const PROJECTS = HOME + '/.claude/projects/-Users-dev-Workspace-pr-watch'
const CALIBRATION = TOOLS + '/usage/usage-calibration.json'
const KEPT = STATE + '/.progress-shares.json'
const WEEK = { week_reset: '2026-10-09T10:00:00Z' }                 // the week: Fri 2 Oct 10:00 Z to Fri 9 Oct 10:00 Z
const IN = '2026-10-07T09:00:00Z'
const BEFORE = '2026-10-01T09:00:00Z'                               // the week before

// A reply of <output> tokens at <at>: 5 units a token, so 200000 is 1 M
const reply = (id: string, output: number, at = IN) =>
  JSON.stringify({ timestamp: at, requestId: 'r' + id, message: { id, model: 'claude-opus-5-5', usage: { output_tokens: output } } }) + '\n'

// A runner session's answer file, its session id and its runner (the .how's second line)
const answer = (name: string, sid: string, lane: string, said = '') => ({ [ANSWERS + '/' + name]: said, [ANSWERS + '/' + name + '.sid']: sid + '\n',
  [ANSWERS + '/' + name + '.how']: 'opus · xhigh · workflows off\n' + lane + '\nqueue\n' })
const log = (sid: string, ...replies: string[]) => ({ [PROJECTS + '/' + sid + '.jsonl']: replies.join('') })

const FILES = {
  [CALIBRATION]: JSON.stringify(WEEK),
  ...answer('20261006-100000-build.txt', 'sA', 'runner'), ...log('sA', reply('a1', 200000), reply('a1', 200000), reply('a0', 100000, BEFORE)),
  [PROJECTS + '/sA/subagents/agent-1.jsonl']: reply('a2', 100000),   // its agent
  ...answer('20261006-110000-build.txt', 'sB', 'bugs', 'READY abc1234 A bug.'), ...log('sB', reply('b1', 100000)),
  ...answer('20261006-120000-fix.txt', 'sC', 'tools'), ...log('sC', reply('c1', 40000)),
  ...answer('20261006-130000-doctor.txt', 'sD', 'runner'), ...log('sD', reply('d1', 60000)),   // the watchdog's lane: others
  ...answer('20261006-140000-triage.txt', 'sE', 'runner'), ...log('sE', reply('e1', 20000)),
  ...answer('20261006-150000-rebase.txt', 'sF', 'bugs'), ...log('sF', reply('f1', 20000)),
  ...answer('20261006-160000-build.txt', 'sA', 'runner', 'Done.\nREADY fff9999 A feature.'),   // sA went on: counted once
  ...answer('20260920-000000-build.txt', 'sOld', 'runner'), ...log('sOld', reply('o1', 900000)),   // weeks ago
}

// The files, and ps listing the processes <alive>
const world = (files: Record<string, string>, alive: string[] = []) => {
  const io: Fake = fakeIo({ files, runs: (argv) => (argv[0] === '/bin/ps' ? alive.map((p) => p + ' 1 01:00 claude').join('\n') : logRuns(io.files)(argv)) })
  return io
}
const readAll = async (io: Fake) => {
  let read = await shares(io, filesOf(io))
  for (let n = 0; n < 6 && !read.shares; n++) read = await shares(io, filesOf(io))
  return read
}
const tails = (io: Fake, sid: string) => io.ran.filter((a) => a[0] === '/usr/bin/tail' && a[3]!.includes('/' + sid)).length

test('the lane of each kind of session: a build, fix or rebase its runner\'s; a doctor, triage or groom others', () => {
  const how = (lane: string) => 'opus · xhigh · workflows off\n' + lane + '\nqueue\n'
  expect(['plan', 'build', 'fix', 'rebase'].map((l) => laneOf('20261006-100000-' + l + '.txt', how('bugs')))).toEqual(['bugs', 'bugs', 'bugs', 'bugs'])
  expect(laneOf('20261006-100000-build.txt', how('runner'))).toBe('runner')
  expect(laneOf('20261006-100000-fix.txt', how('tools'))).toBe('tools')
  expect(['doctor', 'triage', 'groom'].map((l) => laneOf('20261006-100000-' + l + '.txt', how('runner')))).toEqual(['others', 'others', 'others'])
  expect(laneOf('20261006-100000-build.txt', '')).toBe('others')                     // no record of its runner
  expect(labelOf('20261006-100000-rebase.txt')).toBe('rebase')
})

test('the shares from fixed transcripts: its agents counted, the week before not, a session that went on once', async () => {
  const io = world({ ...FILES })
  const f = filesOf(io)
  const first = await shares(io, f)
  expect(first.shares).toBeNull()                                    // a few parts a read: not every session read yet
  let read = first
  for (let n = 0; n < 4 && !read.shares; n++) read = await shares(io, f)
  expect(read.shares).toEqual({ runner: 1.5, bugs: 0.6, testfix: 0, tools: 0.2, rust: 0, others: 0.4 })
  expect(read.answered).toEqual([{ lane: 'runner', result: 'READY fff9999 A feature.', units: 2 },
    { lane: 'bugs', result: 'READY abc1234 A bug.', units: 0.5 }])  // a build's own cost: all of it, the week before too
  expect(tails(io, 'sOld')).toBe(0)
})

test('a read reads on only what grew; a session that ended is not read again; a running one is', async () => {
  const io = world({ ...FILES, [ANSWERS + '/20261006-120000-fix.txt.pid']: '4242\n',
    [ANSWERS + '/20261006-110000-build.txt.pid']: '999\n' }, ['4242'])   // the bug build's process is gone
  const f = filesOf(io)
  for (let n = 0; n < 5; n++) await shares(io, f)
  const sC = PROJECTS + '/sC.jsonl'
  const was = io.files[sC]!.length
  io.files[sC] += reply('c2', 20000)
  io.files[PROJECTS + '/sB.jsonl'] += reply('b2', 900000)           // ended: never read again
  io.ran.length = 0
  const read = await shares(io, f)
  expect(read.shares).toMatchObject({ tools: 0.3, bugs: 0.6 })
  expect(io.ran.filter((a) => a[0] === '/usr/bin/tail')).toEqual([['/usr/bin/tail', '-c', '+' + (was + 1), sC]])
  expect(io.ran.some((a) => a[0] === '/usr/bin/find' && a.includes('-maxdepth'))).toBe(false)   // each transcript found once
  const kept = JSON.parse(io.files[KEPT]!)
  expect(kept.sids.sB).toMatchObject({ done: true, result: 'READY abc1234 A bug.', units: 500000, logs: {} })   // its .pid left
  expect(kept.sids.sC.done).toBeUndefined()                                          // behind: ended all the same; its sums only
})

test('sessions that run never keep the first read of the others from ending', async () => {
  const running = Array.from({ length: 8 }, (_, i) => ({ ...answer('20261007-10000' + i + '-build.txt', 'r' + i, 'runner'),
    [ANSWERS + '/20261007-10000' + i + '-build.txt.pid']: String(100 + i) + '\n', ...log('r' + i, reply('r' + i, 2000)) }))
  const io = world(Object.assign({ ...FILES }, ...running), running.map((_, i) => String(100 + i)))
  const f = filesOf(io)
  let read = await shares(io, f)
  for (let n = 0; n < 12 && !read.shares; n++) {
    for (let i = 0; i < 8; i++) io.files[PROJECTS + '/r' + i + '.jsonl'] += reply('r' + i + '-' + n, 2000)   // each grows each read
    read = await shares(io, f)
  }
  expect(read.shares?.bugs).toBe(0.6)
})

test('a reset that moved by seconds keeps what was read; no calibration: no shares, the builds that answered still', async () => {
  const io = world({ ...FILES })
  await readAll(io)
  io.files[CALIBRATION] = JSON.stringify({ week_reset: '2026-10-09T10:00:01.5Z' })
  io.ran.length = 0
  expect((await shares(io, filesOf(io))).shares?.runner).toBe(1.5)
  expect(io.ran.filter((a) => a[0] === '/usr/bin/tail')).toEqual([])
  const none = world({ ...FILES, [CALIBRATION]: '{}' })
  const read = await readAll(none)
  expect(read.shares).toBeNull()
  expect(read.answered.map((a) => a.result)).toEqual(['READY fff9999 A feature.', 'READY abc1234 A bug.'])
})

test('a new week starts again: what the file kept for another week is dropped', async () => {
  const io = world({ ...FILES, [KEPT]: JSON.stringify({ start: 0, names: { '20261006-100000-build.txt': ['sA'] },
    sids: { sA: { lane: 'runner', label: 'build', result: '', units: 9e6, week: 9e6, done: true, seen: true, logs: {} } } }) })
  const f = filesOf(io)
  let read = await shares(io, f)
  for (let n = 0; n < 4 && !read.shares; n++) read = await shares(io, f)
  expect(read.shares?.runner).toBe(1.5)
})

test('the week starts at its reset less 7 days, the reset moved on in whole weeks; a refill of this week starts it', async () => {
  const io = world({ [CALIBRATION]: JSON.stringify({ week_reset: '2026-09-18T10:00:00Z' }) })   // three weeks before
  expect((await weekStart(io, filesOf(io)))?.toISOString()).toBe('2026-10-02T10:00:00.000Z')
  const refill = (at: string, reset: string) => world({ [CALIBRATION]: JSON.stringify(WEEK),
    [STATE + '/usage-refill.json']: JSON.stringify({ at, week_reset: reset }) })
  const r = refill('2026-10-05T08:00:00Z', '2026-10-09T10:00:05Z')
  expect((await weekStart(r, filesOf(r)))?.toISOString()).toBe('2026-10-05T08:00:00.000Z')
  const old = refill('2026-09-28T08:00:00Z', '2026-10-02T10:00:00Z')          // last week's refill
  expect((await weekStart(old, filesOf(old)))?.toISOString()).toBe('2026-10-02T10:00:00.000Z')
  expect(await weekStart(world({}), filesOf(world({})))).toBeNull()
})
