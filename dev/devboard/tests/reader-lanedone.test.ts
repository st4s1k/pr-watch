// What each app lane put live since you last pressed its Mark all seen: the commits its own "pushed <sha> to main"
// lines name, each live at the next release commit on main (tagged v…), newest first. Never pressed: since midnight.
// Nothing real is read: made-up queue.log lines and git log lines.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { isoSeconds } from '../hooks/reader/clock.ts'
import { laneDone, liveCommits, pushedShas } from '../hooks/reader/lanedone.ts'
import { laneFile } from '../hooks/reader/lanestate.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { fakeIo, REPO, STATE } from './world.ts'

const seen = (lane: string, press: string) => ({ [STATE + '/' + laneFile(lane, false)]: JSON.stringify({ doneSeen: press + '\n' }) })   // the lane's file, by its old name: no state/.lane-ids

const NOW = new Date(2026, 9, 24, 16, 0)
const at = (day: number, h: number, m: number) => isoSeconds(new Date(2026, 9, day, h, m, 10))
const sha = (c: string) => c.repeat(40)
const commit = (c: string, time: string, refs: string, subject: string) => [sha(c), time, refs, subject].join('\t')
// Oldest first, as `git log --reverse` gives them
const LOG = [
  commit('1', at(23, 23, 30), '', 'Yesterday late: a feature'),
  commit('2', at(24, 9, 0), 'tag: v1.70.0', 'Release v1.70.0'),
  commit('3', at(24, 11, 0), '', 'A feature.'),
  commit('4', at(24, 11, 30), '', 'A bug fixed'),
  commit('5', at(24, 11, 40), '', 'A failing test passes'),
  commit('6', at(24, 12, 0), 'tag: v1.70.1, origin/main', 'Release v1.70.1'),
  commit('7', at(24, 14, 0), '', 'Another feature'),
  commit('8', at(24, 14, 20), 'tag: v1.70.2', 'Release v1.70.2'),
  commit('9', at(24, 15, 0), '', 'Not released yet'),
].join('\n')
const LINES = {
  queue: ['2026-10-23 23:30   pushed 1111111 to main', '2026-10-24 11:00   pushed 3333333 to main',
    '2026-10-24 11:01   pushed the queue change to main: 6666666', '2026-10-24 14:00   pushed 7777777 to main',
    '2026-10-24 15:00   pushed 9999999 to main'],
  bugs: ['2026-10-24 11:30   pushed 4444444 to main'],
  testfix: ['2026-10-24 11:40   pushed 5555555 to main'],
  rust: [] as string[],
}
const isLog = (argv: string[]) => argv[0] === 'git' && argv.includes('log')
const read = (files: Record<string, string> = {}, now = NOW) => {
  const io = fakeIo({ now, runs: (argv) => (isLog(argv) ? LOG : undefined), files })
  return { io, done: laneDone(io, filesOf(io), LINES) }
}

test("a lane's pushed commits: its own push lines, never the queue's own pushes", () => {
  expect(pushedShas(LINES.queue)).toEqual(['1111111', '3333333', '7777777', '9999999'])
})

test('a commit goes live at the next release commit; the commits after the last release are not live yet', () => {
  const live = liveCommits(LOG)
  expect(live.map((c) => [c.sha[0], c.at.getHours()])).toEqual([['1', 9], ['2', 9], ['3', 12], ['4', 12], ['5', 12], ['6', 12], ['7', 14], ['8', 14]])
  expect(live[2]!.title).toBe('A feature')
})

test('never pressed: each lane its own commits live since midnight, newest first, each its day, time and short commit', async () => {
  const { io, done } = read()
  const { done: d, seen } = await done
  expect(d.queue).toEqual([
    { title: 'Another feature', time: '14:20', day: '10-24 14:20', sha: '7777777' },
    { title: 'A feature', time: '12:00', day: '10-24 12:00', sha: '3333333' },
    { title: 'Yesterday late: a feature', time: '09:00', day: '10-24 09:00', sha: '1111111' },
  ])
  expect([d.bugs.map((x) => x.title), d.testfix.map((x) => x.title)]).toEqual([['A bug fixed'], ['A failing test passes']])
  expect(seen).toEqual({ queue: '', bugs: '', testfix: '', rust: '' })
  expect(io.ran.filter(isLog)).toEqual([['git', '-C', REPO, 'log', '--first-parent', '--reverse', 'origin/main',
    '--since=2026-10-23T23:00:00', '--format=%H%x09%cI%x09%D%x09%s']])          // one read for all three, an hour before the earliest
})

test('a tests fix released by a features release counts under Tests, not Features', async () => {
  const { done: d } = await read().done
  expect(d.queue.map((x) => x.sha)).not.toContain('5555555')
  expect(d.testfix.map((x) => [x.sha, x.time])).toEqual([['5555555', '12:00']])
})

test('pressed: only what went live after it, kept past midnight until pressed again', async () => {
  const today = await read(seen('queue', '2026-10-24T12:30:00')).done
  expect([today.done.queue.map((x) => x.sha), today.seen.queue, today.done.bugs.length]).toEqual([['7777777'], '12:30', 1])
  const next = await read(seen('bugs', '2026-10-24T09:00:00'), new Date(2026, 9, 25, 10, 0)).done
  expect([next.done.bugs.map((x) => [x.title, x.time]), next.seen.bugs]).toEqual([[['A bug fixed', 'yesterday 12:00']], 'yesterday 09:00'])
  expect(next.done.queue).toEqual([])                                              // never pressed: since this midnight
})

test('pressed while a release was being cut: the release the board had not shown yet still counts as new', async () => {
  const cut = await read(seen('queue', '2026-10-24T12:30:00 ' + sha('2'))).done
  expect(cut.done.queue.map((x) => x.sha)).toEqual(['7777777', '3333333'])           // v1.70.1, made at 12:00, pushed after
  expect([cut.seen.queue, cut.release]).toEqual(['12:30', sha('8')])                 // the newest release, for the next press
  const gone = await read(seen('queue', '2026-10-24T12:30:00 ' + sha('f'))).done
  expect(gone.done.queue.map((x) => x.sha)).toEqual(['7777777'])                     // a release not in the log read: by time
})

test('git says nothing: every lane empty', async () => {
  const io = fakeIo({ now: NOW })
  expect((await laneDone(io, filesOf(io), LINES)).done).toEqual({ queue: [], bugs: [], testfix: [], rust: [] })
})
