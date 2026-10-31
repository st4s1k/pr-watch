// The reader's two PR Watch runners: the feature runner's lines and the bug runner's ("[bugs] ") read apart, the tools
// runner's and the errors loop's lines left to neither, the bug runner's state from made-up log lines and process
// tables, what each runner's builds cost, its Stuck rows and its plain lines, and the daily groom's plain line. Nothing
// real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Bugs, Usage } from '../hooks/model.ts'
import { lanes, notApplied, paused, stopped, tagged, TOOLS } from '../hooks/reader/lanes.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { bugBuildMinutes, buildMinutes, shipping } from '../hooks/reader/shipping.ts'
import { parse } from '../hooks/reader/testsjob.ts'
import { BUGS_BUILDING } from './fixtures.ts'
import { at, fakeIo, STATE, TOOLS as TOOLS_DIR } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)                // the made-up world's own time
const ITEMS = {                                         // the queue folders' item files: two bugs, one feature
  [TOOLS_DIR + '/queue/bugs/a-bug.item']: '**A bug.** *(S · bug)* Text.\n',
  [TOOLS_DIR + '/queue/bugs/another-bug.item']: '**Another bug.** *(S · bug)* Text.\n',
  [TOOLS_DIR + '/queue/app/a-feature.item']: '**A feature.** *(M · feature)* Text.\n',
}
const LOG = [
  '2026-10-06 01:00 start: A feature. (while the item before is tested)',
  '2026-10-06 01:00 [bugs] start: A bug.',
  '2026-10-06 01:00 tests v1.77.0: the full suite, beside the builds',
  '2026-10-06 01:15 [bugs]   build session: READY abcdef1234 A bug. · 1.00 M units since 2026-10-05T22:00:00Z (40 replies)',
  '2026-10-06 01:15 [bugs]   abcdef1 does not parse: bin/x.py',
  '2026-10-06 01:18 [bugs]   fix session: READY 1234567890 fix · 0.20 M units since 2026-10-05T22:16:00Z (9 replies)',
  '2026-10-06 01:18 [bugs]   1234567 parses (the tests job tests its release)',
  '2026-10-06 01:19 [bugs]   pushed 1234567 to main',
  '2026-10-06 01:23 [bugs]   released v1.77.1',
  '2026-10-06 01:30   build session: READY fedcba9876 A feature. · 5.00 M units since 2026-10-05T22:00:00Z (200 replies)',
  '2026-10-06 01:30   fedcba9 parses (the tests job tests its release)',
  '2026-10-06 01:31   pushed fedcba9 to main',
  '2026-10-06 01:35   released v1.78.0',
  '2026-10-06 01:36 [bugs] no bugs queued: waiting for one',
]
const proc = (pid: string, ppid: string, secs: number, command: string): Proc => ({ pid, ppid, secs, command })
const LOOP = proc('9001', '1', 900, '/bin/bash /x/run-queue.sh loop')
const FEATURE_LOOP = proc('8001', '1', 900, '/bin/bash /x/run-queue.sh loop')
const BUILD = proc('9002', '9001', 120, 'claude -p You are a fresh pr-watch build session')
const ANOTHER = '2026-10-06 01:40 start: Another bug.'

// The feature runner's lines and the bug runner's, the tests job's left out
const split = (log: string[]) => lanes(log, parse(log).job)

test("the bug runner's lines are its own, with the tag taken off", async () => {
  const io = fakeIo()
  const { items, bugs } = split(LOG)
  expect(items.filter((l) => l.includes('[bugs]') || l.includes('tests v'))).toEqual([])
  expect(bugs[0]).toBe('2026-10-06 01:00 start: A bug.')
  expect(bugs.at(-2)).toBe('2026-10-06 01:23   released v1.77.1')
  expect((await shipping(io, items, '', null))?.commit).toBe('fedcba9')       // each runner's own item
  expect((await shipping(io, bugs, '', null))?.commit).toBe('1234567')
  expect(buildMinutes(items)).toBe(30)
  expect(buildMinutes(bugs)).toBe(15)
  expect(bugBuildMinutes(bugs, items)).toBe(15)                               // the bug runner's own builds
  expect(bugBuildMinutes([], items)).toBe(30)                                 // none yet: the feature runner's
})

test("the tools runner's lines are neither runner's", () => {
  const log = [...LOG, '2026-10-06 01:40 [tools] start: A tools item.', '2026-10-06 01:41 [tools] stopping: no worktree']
  expect(split(log)).toEqual(split(LOG))
  expect(tagged(log, TOOLS)).toEqual(['2026-10-06 01:40 start: A tools item.', '2026-10-06 01:41 stopping: no worktree'])
  const built = [...log, '2026-10-06 02:05 [tools]   build session: READY abc1234 A tools item. · 2.1 M units since x']
  expect(buildMinutes(tagged(built, TOOLS))).toBe(25)                       // the tools runner's usual build, from its own lines
})

test("the usage gate's note, which has no stamp, goes with the pause line after it: each runner its own room time", () => {
  const note = (room: string) => 'Build waits for room: the builds used 6.3 % today. Room about ' + room + '.'
  const log = [note('08:26'), '2026-10-20 03:25 [bugs] paused by the usage gate; looking again in 30 min',
    note('07:10'), '2026-10-20 03:25 paused by the usage gate; looking again in 30 min',
    note('06:59'), '2026-10-20 03:25 [tools] paused by the usage gate; looking again in 30 min']
  const { items, bugs } = split(log)
  expect([paused(items)?.until, paused(bugs)?.until, paused(tagged(log, TOOLS))?.until]).toEqual(['07:10', '08:26', '06:59'])
  expect(tagged(log, TOOLS)).toEqual([note('06:59'), '2026-10-20 03:25 paused by the usage gate; looking again in 30 min'])
})

test("the errors loop's lines are neither runner's", async () => {
  const log = [...LOG, '2026-10-06 01:40 errors: 1 new: a step was stopping the watch',
    '2026-10-06 01:41 errors:   triage session: no result line (see x) · 0.10 M units since 2026-10-05T22:40:00Z (3 replies)',
    '2026-10-06 01:41 errors: the triage did not finish (no result line): again in the next batch']
  const { items, bugs } = split(log)
  expect({ items, bugs }).toEqual(split(LOG))
  expect(await stopped(fakeIo(), items)).toBeNull()                          // "stopping" in a record is no stop
})

// ps's lines: the feature runner's loop, the bug runner's loop and its build
const PS = ['    1     0   01:00:00 /sbin/launchd', ' 8001     1      15:00 /bin/bash /x/run-queue.sh loop',
  ' 9001     1      15:00 /bin/bash /x/run-queue.sh loop',
  ' 9002  9001      02:00 claude -p You are a fresh pr-watch build session']

// A read with nothing in it: the runner and the watchdog running, nothing failed
const BASE: BoardData = { now: '12:00', runner: { running: true }, watchdog: { running: true, doctors: 0, doctors_max: 3, last: '' },
  inbox: [], failing: [], testing: null }

test('a pause is still the pause with other lines after it, until the runner starts an item again', () => {
  // the maintainer, 2026-10-20: the feature card said "Nothing builds or ships now" while the runner was paused since
  // 11:25; a release line (11:46) of another job came after its pause line
  const log = ['Build waits for room: 37 % ... Room about 12:43.', '2026-10-20 11:25 paused by the usage gate; looking again in 30 min',
    '2026-10-20 11:46   released v1.208.0', '2026-10-20 11:50 groom: 0 dropped']
  expect(paused(log)).toEqual({ until: '12:43', next_look: '11:55' })
  expect(paused([...log, '2026-10-20 11:57 start: An item'])).toBeNull()
})

test("the gate's pause says until when: room for the build, or the week's last 12 h when they come first", () => {
  const log = (note: string) => [note, '2026-10-07 12:00 paused by the usage gate; looking again in 30 min']
  expect(paused(log('Build waits for room: 37 % ... about 0.2 %. Room about 02:10, no pause from Sun 20:00. Small'))).toEqual(
    { until: '02:10', next_look: '12:30' })                                  // today's time without its day
  expect(paused(log('Build waits for room: 55 % ... (5 % ahead). Room about Thu 14:20, no pause from Sun 20:00.'))?.until)
    .toBe('Thu 14:20')
  expect(paused(log('Build waits for room: 95 % ... (45 % ahead). No pause from Sun 20:00. Small'))?.until).toBe('Sun 20:00')
  expect(paused(log('Build paused: 55 % ... (5 % ahead). On pace again about Thu 14:20, no pause from Sun 20:00. Small'))?.until)
    .toBe('Thu 14:20')                                                      // as usage.py said it before
  // the runner's own "looking again about 11:32" is the next look (2026-10-20: "room about 11:31" shown at 11:51 while paused)
  expect(paused(['Build waits for room: 37 % ... Room about 11:31.',
    '2026-10-20 11:10 paused by the usage gate; looking again about 11:32, or as soon as the gate changes'])).toEqual(
    { until: '11:31', next_look: '11:32' })
})

