// The reader's two PR Watch runners: the feature runner's lines and the bug runner's ("[bugs] ") read apart, the tools
// runner's and the errors loop's lines left to neither, the bug runner's state from made-up log lines and process
// tables, what each runner's builds cost, its Stuck rows and its plain lines, and the daily groom's plain line. Nothing
// real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Bugs, Usage } from '../hooks/model.ts'
import { laneRunner, planned } from '../hooks/reader/building.ts'
import { holds, lanes, notApplied, paused, stopped, tagged, TOOLS } from '../hooks/reader/lanes.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { read } from '../hooks/reader/progress.ts'
import { queue } from '../hooks/reader/queue.ts'
import { bugBuildMinutes, buildMinutes, shipping } from '../hooks/reader/shipping.ts'
import { costs, stuck } from '../hooks/reader/stuck.ts'
import { parse } from '../hooks/reader/testsjob.ts'
import { text } from '../hooks/reader/words.ts'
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

test('the feature runner shows a gate wait only when the gate is not "the whole week"', async () => {
  const wait = '2026-10-06 01:50 paused by the usage gate; looking again in 30 min'
  const log = { '/check/queue.log': [...LOG, wait].join('\n') + '\n' }
  const budget = await wholeRead({ ...log, [STATE + '/gate.json']: '{"mode": "budget"}' })
  const whole = await wholeRead({ ...log, [STATE + '/gate.json']: '{"mode": "whole"}' })
  expect([!!budget.runner.paused, whole.runner.paused]).toEqual([true, null])
})

test("a planned restart is each runner's own mark", async () => {
  expect(await planned(fakeIo(), 'pr-watch-bugs')).toBe(false)
  const io = fakeIo({ files: { [STATE + '/.restart-pr-watch-bugs']: '' } })
  expect(await planned(io, 'pr-watch-bugs')).toBe(true)
  expect(await planned(io, 'pr-watch-queue')).toBe(false)
  const { items, bugs } = split(LOG)
  expect((await laneRunner(io, bugs, [FEATURE_LOOP], new Set(['9001']), [], items)).runner.state).toBe('restarting')
})

test('an inbox file not applied in the last day is read for the notifications', () => {
  const failed = 'inbox not applied: runner/inbox-apply.py failed (its error above in queue.log)'
  const log = [
    at('06:00', '  not queued: 01-old.item: x', '2026-10-06'),               // more than a day ago
    at('10:00', '  not queued: 18-card-top.item: its first line starts with a number'),
    at('11:00', '[bugs]   not dropped: remove-x.txt: not found: X'),
    at('11:30', '[testfix]   not queued: 03-t.item: no title'),
    at('11:00', '  flaky t: parked: named in flaky.log, not queued, until the in-place writes item'),
    at('11:00', '[bugs]   ' + failed),
    at('12:00', '[bugs]   ' + failed),
  ]
  expect(notApplied(log, NOW)).toEqual([
    { time: '2026-10-07 10:00', lane: '', text: 'not queued: 18-card-top.item: its first line starts with a number' },
    { time: '2026-10-07 11:00', lane: 'bugs', text: 'not dropped: remove-x.txt: not found: X' },
    { time: '2026-10-07 11:30', lane: 'testfix', text: 'not queued: 03-t.item: no title' },   // the tests runner's own
    { time: '2026-10-07 11:00', lane: 'bugs', text: failed },                 // said at each look, told once
  ])
})

test("the errors loop's lines are neither runner's", async () => {
  const log = [...LOG, '2026-10-06 01:40 errors: 1 new: a step was stopping the watch',
    '2026-10-06 01:41 errors:   triage session: no result line (see x) · 0.10 M units since 2026-10-05T22:40:00Z (3 replies)',
    '2026-10-06 01:41 errors: the triage did not finish (no result line): again in the next batch']
  const { items, bugs } = split(log)
  expect({ items, bugs }).toEqual(split(LOG))
  expect(await stopped(fakeIo(), items)).toBeNull()                          // "stopping" in a record is no stop
})

test('the bug runner waits, builds, stops, is off or waits at the ship lock', async () => {
  const io = fakeIo({ files: ITEMS })
  const { items, bugs } = split(LOG)
  const tree = new Set(['9001', '9002'])
  const state = async (table: Proc[], lines: string[]) => (await laneRunner(io, lines, table, tree, [], items)).runner.state
  expect(await state([FEATURE_LOOP, LOOP], bugs)).toBe('waiting')
  expect(await state([FEATURE_LOOP, LOOP, BUILD], [...bugs, ANOTHER])).toBe('building')
  expect(await state([FEATURE_LOOP], [...bugs, '2026-10-06 01:50 stopping: the build session did not finish'])).toBe('stopped')
  expect(await state([FEATURE_LOOP], [])).toBe('off')
  const lock = '2026-10-06 01:52   waits for the runner\'s queue change, then pushes the queue change'
  const idle = fakeIo({ files: { ...ITEMS, [STATE + '/.bugs-idle']: '' } })   // left from its last look
  expect((await laneRunner(idle, bugs, [FEATURE_LOOP, LOOP], tree, [], items)).runner.state).toBe('waiting')
  const atLock = await laneRunner(idle, [...bugs, lock], [FEATURE_LOOP, LOOP], tree, [], items)
  expect([atLock.runner.state, atLock.runner.waits?.holder]).toEqual(['running', "the runner's queue change"])   // not "waiting for a bug"
  const b = await laneRunner(io, [...bugs, ANOTHER], [FEATURE_LOOP, LOOP, BUILD], tree, [], items)
  expect(b.building?.item).toBe('Another bug.')
  const q = await queue(io, filesOf(io), null, b.building!.item)
  expect(q.bugs.map((i) => [i.title, i.building])).toEqual([['Another bug', true], ['A bug', false]])   // the item being built first
  expect(q.next.map((i) => [i.title, i.building])).toEqual([['A feature', false]])
})

// ps's lines: the feature runner's loop, the bug runner's loop and its build
const PS = ['    1     0   01:00:00 /sbin/launchd', ' 8001     1      15:00 /bin/bash /x/run-queue.sh loop',
  ' 9001     1      15:00 /bin/bash /x/run-queue.sh loop',
  ' 9002  9001      02:00 claude -p You are a fresh pr-watch build session']

// One whole read of another log and the queue folders, the bug runner building since 01:40 yesterday; <files>: more files,
// <procs>: ps's lines
async function wholeRead(files: Record<string, string> = {}, procs = PS) {
  const log = '/check/queue.log'
  const ps = procs.join('\n') + '\n'
  const io = fakeIo({ files: { [log]: [...LOG, '2026-10-06 01:40 [bugs] start: Another bug.'].join('\n') + '\n', ...ITEMS,
    ...files }, runs: (argv) => (argv[0] === '/bin/ps' ? ps : argv[0] === 'tmux' && argv.includes('pr-watch-bugs') ? '9001\n' : undefined) })
  return (await read(io, { json: true, peek: true, given: { log } })).data
}

test('one whole read of another log and the queue folders: the bug runner builds, its item first in its list', async () => {
  const data = await wholeRead()
  expect([data.runner.running, data.bugs?.runner.state, data.bugs?.building?.item]).toEqual([true, 'building', 'Another bug.'])
  expect(data.bugs?.queue?.next.map((i) => [i.title, i.building])).toEqual([['Another bug', true], ['A bug', false]])
  expect(data.queue?.next.map((i) => [i.title, i.building])).toEqual([['A feature', false]])
  expect([data.building, data.ship?.commit, data.bugs?.ship?.commit]).toEqual([null, 'fedcba9', '1234567'])
})

test('one whole read: a system the daily run found red in the last day is in the board data, once (reader/redsystems.ts)', async () => {
  const red = '2026-10-07 04:12 [rust] systems a1b2c3d: fails on windows'
  const old = '2026-10-05 04:12 [rust] systems 0d0d0d0: fails on linux'
  const log = [...LOG, '2026-10-06 01:40 [bugs] start: Another bug.', old, red, red].join('\n') + '\n'
  const data = await wholeRead({ '/check/queue.log': log })
  expect(data.systems).toEqual([{ system: 'windows', sha: 'a1b2c3d', time: '2026-10-07 04:12' }])
  expect((await wholeRead()).systems).toEqual([])
})

test("the bug build's usual time is the middle of past builds of its size and kind, else its runner's own builds", async () => {
  const past = { '20261005-1000-build.txt': { units: 1, size: 'S', kind: 'bug', minutes: 40 },
    '20261005-1100-build.txt': { units: 1, size: 'S', kind: 'bug', minutes: 50 },
    '20261005-1200-build.txt': { units: 9, size: 'M', kind: 'feature', minutes: 90 } }
  const sids = Object.fromEntries(Object.keys(past).map((n) => [TOOLS_DIR + '/sessions/' + n + '.sid', 's\n']))
  const data = await wholeRead({ ...sids, [STATE + '/.build-costs.json']: JSON.stringify(past) })
  expect(data.bugs?.building?.expected).toBe(45)                            // its S bugs' 40 and 50
  expect((await wholeRead()).bugs?.building?.expected).toBe(15)             // none: the bug runner's builds
})

test("one whole read: each queued item with its runner's usual build, the bug being built with how long it ran", async () => {
  const data = await wholeRead()                                             // the bug runner's build: 15 min, 2 min in
  expect(data.bugs?.queue?.next.map((i) => [i.minutes, i.ran])).toEqual([[15, 2], [15, undefined]])
  expect(data.queue?.next.map((i) => [i.minutes, i.ran])).toEqual([[30, undefined]])   // the feature runner's: 30 min
})

test('a doctor whose prompt names run-queue.sh push keeps no stopped runner running; a push by hand does', async () => {
  const [launchd = '', , bugLoop = '', bugBuild = ''] = PS          // the feature runner's loop gone
  const doctor = ' 7001     1      05:00 claude -p Trouble ... the runner stopped ... run-queue.sh push <sha> ...'
  const push = ' 7002     1      00:10 /bin/bash ./run-queue.sh push abc1234'
  expect((await wholeRead({}, [launchd, bugLoop, bugBuild, doctor])).runner.running).toBe(false)
  expect((await wholeRead({}, [launchd, bugLoop, bugBuild, push])).runner.running).toBe(true)
})

test("the board reads the watchdog's notes of the Mac's sleep: a build that slept all but a few minutes is not stuck", async () => {
  const build = async (files: Record<string, string>) => (await wholeRead(files)).bugs?.flight?.stages[0]
  expect(await build({})).toMatchObject({ name: 'Build', stuck: true })
  const from = new Date(2026, 9, 6, 1, 41).getTime() / 1000
  const asleep = `${from} 0\n${NOW.getTime() / 1000} ${NOW.getTime() / 1000 - from - 300}\n`   // awake 5 min of it
  expect((await build({ [STATE + '/.mac-sleep']: asleep }))?.stuck).toBeUndefined()
})

test("a fix in one runner never takes the other's build", async () => {
  const subjects: Record<string, string> = { abcdef1: 'A bug, first', '1234567': 'A bug', fedcba9: 'A feature' }
  const io = fakeIo({ runs: (argv) => argv.slice(6).filter((s) => s.slice(0, 7) in subjects)
    .map((s) => s.slice(0, 7) + '\t' + s + '\t' + subjects[s.slice(0, 7)] + '\n').join('') })
  const { items, bugs } = split(LOG)
  expect((await costs(io, bugs, '/repo')).by_subject).toEqual({ 'A bug': 1.2 })
  expect((await costs(io, items, '/repo')).by_subject).toEqual({ 'A feature': 5 })
})

// A read with nothing in it: the runner and the watchdog running, nothing failed
const BASE: BoardData = { now: '12:00', runner: { running: true }, watchdog: { running: true, doctors: 0, doctors_max: 3, last: '' },
  inbox: [], failing: [], testing: null }

test('a stopped bug runner is stuck, and an off one only with bugs waiting', () => {
  const stop = { item: 'A bug.', why: 'the build session did not finish', time: '01:40' }
  const rows = stuck({ ...BASE, bugs: { runner: { running: false, state: 'stopped', stopped: stop }, queue: { next: [], count: 1 } } })
  expect(rows.map((r) => [r.key, r.tone, r.what])).toEqual([['bugs-stopped:01:40:A bug.', 'error', 'bug runner stopped: the build session did not finish']])
  const off = (n: number) => stuck({ ...BASE, bugs: { runner: { running: false, state: 'off', stopped: null }, queue: { next: [], count: n } } })
  expect(off(2).map((r) => r.what)).toEqual(['2 bugs wait: the bug runner is not running'])
  expect(off(0)).toEqual([])
})

// The line of /progress that starts with <start>, and the lines after it that go on with it (indented deeper)
const said = (d: Partial<BoardData>, start: string) => {
  const lines = text({ ...BASE, ...d }, 'today')
  const at = lines.findIndex((l) => l.startsWith(start))
  if (at < 0) return undefined
  const end = lines.findIndex((l, i) => i > at && !l.startsWith(' '.repeat(start.length - start.trimStart().length + 1)))
  return lines.slice(at, end < 0 ? undefined : end).join('\n')
}

test('the plain gate words say where builds pause, the gate\'s times, the last 12 h or off', () => {
  const u: Usage = { window: 5, window_resets: '15:20', week: 20, week_resets: 'Mon 12 08:00', calendar: 11, pace: '9 % to spare',
    gate_points: 15, gate_on: true, gate_back: '', gate_opens: 'Sun 20:00' }
  const usage = (change: Partial<Usage>) => said({ usage: { ...u, ...change } }, 'Usage')!.split('\n').slice(1)
  const week = (pace: string) => '  20.0 % of the week · calendar 11.0 % · ' + pace
  expect(usage({})).toEqual([week('9 points to spare'), '  builds pause past 15 points ahead, no pause from Sun 20:00'])   // too long for one
  expect(usage({ pace: '9 % ahead', gate_points: 0, gate_back: 'Thu 14:20' }))
    .toEqual([week('9 points ahead'), '  builds pause past the calendar, builds go on about Thu 14:20, no pause from Sun 20:00'])
  expect(usage({ pace: '9 % ahead', gate_points: 0, gate_free: true })).toEqual([week('9 points ahead') + " · no pause in the week's last 12 h"])
  expect(usage({ gate_points: 22, gate_on: false })).toEqual([week('9 points to spare') + ' · builds never wait'])
  expect(usage({ gate_mode: 'workdays', gate_on: false, gate_keep: 24 })).toEqual([week('9 points to spare') + ' · builds stop at 76 %'])
  expect(usage({ calendar: null })).toEqual(['  20.0 % of the week'])            // no calendar: no pace and no gate
})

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

test("the Bugs row says the bug runner's state, and what waits when it builds nothing", () => {
  const b: Bugs = { runner: { running: true, state: 'waiting' }, flight: null, building: null, queue: { next: [], count: 0 }, inbox: ['x'] }
  expect(said({ bugs: b }, '  Bugs ')).toBe('  Bugs    waiting for a bug (it looks at main every 5 min)\n          nothing in its list, 1 in the inbox')
  const off: Bugs = { ...b, runner: { running: false, state: 'off' }, inbox: ['x', 'y'], queue: { next: [], count: 2 } }
  expect(said({ bugs: off }, '  Bugs ')).toBe('  Bugs    not running (start it with run-queue.sh start)\n          2 in its list, 2 more in the inbox')
  expect(said({ bugs: off, stop: { how: 'now', since: '18:02', waits: '', ended: '18:03' } }, '  Bugs '))
    .toMatch(/^  Bugs    stopped by you\n/)                                    // the board's Stop: no alarm
  const building: Bugs = { ...b, building: { item: 'A bug.', minutes: 4, seconds: 0, note: '', label: 'build' }, flight: BUGS_BUILDING.flight }
  expect(said({ bugs: building }, '  Bugs ')).toBe('  Bugs    A bug · 4 min\n'
    + '          shipping Bug number 1 (abcdef1) · release: v1.72.5 · being cut, 1 of ~3 min')
})

test('Needs your answer says what the daily groom asks you, the question first and then its proof', () => {
  const groom = { when: 'Mon 03:10', dropped: 1, asks: [{ list: 'queue', title: 'Maybe shipped.', why: 'v1.89.0 has it?' },
    { list: 'bugs', title: 'Old bug', why: 'fixed in 37281a8' }] }
  expect(said({ queue: { next: [], count: 0, flaky: [], groom } }, 'Needs your answer'))
    .toBe('Needs your answer\n  1. Drop item "Maybe shipped"? v1.89.0 has it?\n  2. Drop bug "Old bug"? Fixed in 37281a8.')
})

test('a runner holds for a ticket session until "goes on" or an item starts: its words, with no time', () => {
  const log = ['2026-10-21 13:17   holds: ABC-101 waits for the Mac since 13:17', '2026-10-21 13:18   released v1.9.0']
  expect(holds(log)).toBe('ABC-101 waits for the Mac')
  expect(holds([...log, '2026-10-21 13:20   holds: ABC-101, ABC-202 wait for the Mac since 13:05'])).toBe('ABC-101, ABC-202 wait for the Mac')
  expect(holds([...log, '2026-10-21 13:30   goes on: no ticket waits'])).toBe('')
  expect(holds([...log, '2026-10-21 13:30 start: An item'])).toBe('')
  expect(holds([])).toBe('')
  const mixed = ['2026-10-21 13:17 [tools] ' + '  holds: ABC-101 waits for the Mac since 13:17', '2026-10-21 13:17   holds: ABC-202 waits for the Mac']
  expect(holds(tagged(mixed, TOOLS))).toBe('ABC-101 waits for the Mac')      // each runner reads its own lines
})
