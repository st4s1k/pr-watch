// The switches (runner/ts/control.ts) and the restart (restart.ts) on a made-up world: start starts each loop that does
// not run, in order, the runners with their STOP files gone; a feature runner that runs is said; stop, stop-bugs and
// stop-tools; the loops turned off; Pause ends the runners' sessions, a runner's own Pause only its own; status; the
// restart marks only the runners that run and waits in its own tmux session, the watchdog again at once, and leaves
// one you stopped after its item (stop-bugs while it waits too); restart-wait starts each again once it ended, never
// twice, then the watchdog, unless turned off; stop-tests marks the tests job
// off for the watchdog, start turns it on; unwatch forgets what the watchdog saw.
// The bash side: stopreal.test.mjs, and toolsreal.test.mjs (the restart after runner files).
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { holdsOf, keyOf, pause, pauseAt, resume, RUNNERS, setWait, startAll, startOne, startTests, startRunner, status, stopAfter, turnOff } from '../control.ts'
import { controlWorld as realControl } from '../controlworld.mjs'
import { restart, restartWait } from '../restart.ts'
import { folders } from '../world.mjs'
import { controlWorld, marks } from './controlkit.mjs'
import { tempDir } from './tempdir.mjs'

const NICE = 'nice -n 10 caffeinate -i'

test('start starts each loop that does not run, in order, the runners with their STOP files gone', () => {
  const w = controlWorld({ alive: ['pr-watch-health'], files: { STOP: '', 'STOP-tools': '', '.restarting': '' } })
  startAll(w, 'abc1234')
  assert.deepEqual(w.started, [`pr-watch-watchdog ${NICE} /t/run-queue.sh watch`,
    'pr-watch-errors nice -n 10 /t/run-queue.sh errors', `pr-watch-tests ${NICE} /t/run-queue.sh tests`,
    `pr-watch-bugs LANE=bugs FIRST= ${NICE} /t/run-queue.sh loop`,
    `pr-watch-testfix LANE=testfix FIRST= ${NICE} /t/run-queue.sh loop`, `pr-watch-tools-runner LANE=tools ${NICE} /t/runner/tools-runner.sh loop`,
    `pr-watch-refactor LANE=refactor FIRST= ${NICE} /t/run-queue.sh loop`,
    `pr-watch-refactor-2 LANE=refactor BUILDER=2 FIRST= ${NICE} /t/run-queue.sh loop`, `pr-watch-queue FIRST=abc1234 ${NICE} /t/run-queue.sh loop`])
  assert.deepEqual(marks(w), [])                    // no restart waits: its mark goes too
  assert.deepEqual(w.printed, ['started: tmux attach -t pr-watch-queue (log: /t/state/queue.log)'])
})

test('start with the feature runner running says so; a restart that waits keeps its mark', () => {
  const w = controlWorld({ alive: ['pr-watch-queue', 'pr-watch-restart'], files: { STOP: '', '.restarting': '' } })
  startAll(w, '')
  assert.deepEqual(w.printed, ['already running: tmux attach -t pr-watch-queue'])
  assert.deepEqual(marks(w), ['.restarting', 'STOP'])
})

test('stop-bugs, stop-testfix, stop-tools and stop-refactor stop their runners in the holds; the loops are turned off by name', () => {
  const w = controlWorld({ alive: ['pr-watch-tests'] })
  stopAfter(w, 'stop-tools')
  assert.deepEqual(marks(w), ['STOP-tools'])
  stopAfter(w, 'stop-testfix')
  assert.deepEqual(marks(w), ['STOP-testfix', 'STOP-tools'])
  stopAfter(w, 'stop-bugs')
  stopAfter(w, 'stop-refactor')
  assert.deepEqual(marks(w), ['STOP-bugs', 'STOP-refactor', 'STOP-testfix', 'STOP-tools'])
  assert.equal(w.said.at(-1), 'stop: the Refactor runner stops after the item it runs now, by Claude, from the command line')
  turnOff(w, 'stop-tests')
  turnOff(w, 'unwatch')
  assert.deepEqual(w.killed, ['pr-watch-tests', 'pr-watch-watchdog'])
  assert.deepEqual(w.printed.slice(-2), ['the tests job is off (start turns it on)', 'the watchdog is off (start turns it on)'])
  assert.deepEqual(Object.keys(holdsOf(w).holds.waiting).sort(), ['suite', 'watchdog'])   // the watchdog leaves them off
  startAll(w, '')
  assert.ok(!('suite' in holdsOf(w).holds.waiting) && w.has('pr-watch-tests'))   // start turns it on
})

test('Pause writes when, ends each runner session by its pid and says so; Resume takes it away', () => {
  const w = controlWorld()
  w.pidsOf = ['701', '702']
  pause(w)
  assert.equal(holdsOf(w).holds.paused.all, '2026-10-07T18:02:00')
  assert.deepEqual(w.ended, ['701', '702'])
  assert.deepEqual(w.said, ['paused by Claude, from the command line: the Claude sessions stop now and go on at Resume'])
  resume(w)
  assert.deepEqual(holdsOf(w).holds.paused, {})
  assert.deepEqual(w.printed, ['paused', 'resumed (each runner goes on once the health check is green)'])
})

test('pause bugs ends only the bug runner\'s session, in its own lines; resume bugs leaves the others paused', () => {
  const w = controlWorld({ files: { 'PAUSED-tools': '' } })
  w.pidsOf = ['701', '702', '703']
  w.laneOf = { 701: 'queue', 702: 'bugs', 703: '' }   // 703: a doctor's, no runner's
  assert.equal(pause(w, 'bugs'), 0)
  assert.deepEqual([w.ended, marks(w)], [['702'], ['PAUSED-bugs', 'PAUSED-tools']])
  assert.equal(holdsOf(w).holds.paused.bugs, '2026-10-07T18:02:00')
  assert.deepEqual(w.said, ["[bugs] paused by Claude, from the command line: the bug runner's Claude session stops now and goes on at Resume"])
  assert.equal(resume(w, 'bugs'), 0)
  assert.deepEqual(marks(w), ['PAUSED-tools'])
  assert.deepEqual(w.printed, ['the bug runner paused',
    'the bug runner resumed (it goes on once the health check is green; still paused on its own: the tools runner)'])
  pause(w)                                          // the header's Pause: every session; its Resume leaves tools paused
  assert.deepEqual(w.ended, ['702', '701', '702', '703'])
  resume(w)
  assert.deepEqual(marks(w), ['PAUSED-tools'])
  assert.equal(w.said.at(-1), 'resumed every runner, by Claude, from the command line')
  assert.equal(pause(w, 'errors'), 2)               // nothing pauses so: said, nothing paused
  assert.deepEqual([w.printed.at(-1), marks(w)], ['nothing called errors pauses: queue, bugs, testfix, tools, refactor or tests', ['PAUSED-tools']])
})

test('resume ends a runner\'s old loop when its restart waits; one with no restart, or still paused, stays', () => {
  const w = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-tools-runner'],
    files: { '.restart-pr-watch-bugs': '', '.restart-pr-watch-tools-runner': '' } })
  pause(w)
  resume(w, 'bugs')
  assert.deepEqual(w.killed, ['pr-watch-bugs'])     // under the top Pause the others stay paused on their own: tools stays
  const own = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-tools-runner'],
    files: { '.restart-pr-watch-bugs': '', '.restart-pr-watch-tools-runner': '' } })
  pause(own, 'bugs')
  pause(own, 'tools')
  resume(own, 'bugs')
  assert.deepEqual(own.killed, ['pr-watch-bugs'])   // the restart wait starts it again on the new code
  const plain = controlWorld({ alive: ['pr-watch-bugs'] })
  pause(plain, 'bugs')
  resume(plain, 'bugs')
  assert.deepEqual(plain.killed, [])                // no restart waits: it resumes in place
})

test('under the top Pause a runner\'s Resume ends it and pauses the others on their own; the top Pause again keeps them', () => {
  const w = controlWorld({ files: { PAUSED: '2026-10-07T17:00:00\n', 'PAUSED-refactor': '2026-10-07T17:10:00\n' } })
  assert.equal(resume(w, 'bugs'), 0)
  assert.deepEqual(marks(w), ['PAUSED-app', 'PAUSED-refactor', 'PAUSED-tests', 'PAUSED-tools'])   // no PAUSED, no PAUSED-bugs
  assert.equal(holdsOf(w).holds.paused.refactor, '2026-10-07T17:10:00')   // paused before: its time kept
  assert.equal(holdsOf(w).holds.paused.app, '2026-10-07T18:02:00')
  assert.equal(w.printed.at(-1), "the bug runner resumed (it goes on once the health check is green; the top line's Pause is over, " +
    'the other runners are paused on their own)')
  const { all, ...before } = (pause(w), holdsOf(w).holds.paused)   // the top Pause again: the others unchanged
  assert.ok(all)
  assert.deepEqual(before, { app: '2026-10-07T18:02:00', refactor: '2026-10-07T17:10:00', tests: '2026-10-07T18:02:00', tools: '2026-10-07T18:02:00' })
})

test('pause tests: the suite running now ends, the job started again to wait for Resume; resume tests takes it away', () => {
  const running = '{"state": "running", "tag": "v1.2.0"}\n'
  const w = controlWorld({ alive: ['pr-watch-tests'], files: { 'tests-job.json': running } })
  w.pidsOf = ['701']
  w.laneOf = { 701: 'queue' }
  assert.equal(pause(w, 'tests'), 0)
  assert.equal(holdsOf(w).holds.paused.suite, '2026-10-07T18:02:00')
  assert.deepEqual([w.ended, w.killed], [[], ['pr-watch-tests']])   // no runner's session; the suite ends
  assert.deepEqual(w.started, [`pr-watch-tests ${NICE} /t/run-queue.sh tests`])
  assert.deepEqual(w.said, ['tests: paused by Claude, from the command line: the suite running now ends; at Resume the newest release is tested'])
  assert.deepEqual(w.printed, ['the tests job paused'])
  assert.equal(resume(w, 'tests'), 0)
  assert.deepEqual(marks(w), [])
  assert.equal(w.said.at(-1), 'tests: resumed by Claude, from the command line')
  assert.equal(w.printed.at(-1), 'the tests job resumed: it tests the newest release within 2 min')
  const idle = controlWorld({ alive: ['pr-watch-tests'], files: { 'tests-job.json': '{"state": "idle"}\n' } })
  pause(idle, 'tests')                              // no suite runs: the job naps on, held at its next look
  const off = controlWorld({ files: { 'tests-job.json': running } })
  pause(off, 'tests')                               // turned off, or killed mid-suite: it stays off
  assert.deepEqual([idle.killed, idle.started, off.killed, off.started], [[], [], [], []])
  assert.equal(pauseAt(off, 'tests', 'An item.'), 2)   // no queue of its own: no pause here
  assert.equal(off.printed.at(-1), 'no runner tests: queue, bugs, testfix, tools or refactor')
})

test("a runner's own Pause finds its sessions by their .how; each runner's lane names its Pause", (it) => {
  const t = tempDir(it, 'lanepids')
  mkdirSync(join(t, 'sessions'))
  const session = (name, pid, how) => {
    writeFileSync(join(t, 'sessions', `${name}.txt.pid`), `${pid}\n`)
    writeFileSync(join(t, 'sessions', `${name}.txt.how`), how)
  }
  session('1-build', 701, 'opus · max · workflows off\nrunner\nqueue\n')
  session('2-build', 702, 'opus · max · workflows off\nbugs\nbugs\n')
  session('3-doctor', 703, 'opus · max · workflows off\nrunner\n\n')   // the watchdog's: no runner's Pause holds it
  const w = realControl({ t, s: join(t, 'state'), log: join(t, 'state', 'queue.log') })
  const got = [w.pids('bugs'), w.pids('queue'), w.pids('tools'), w.pids()]
  assert.deepEqual(got, [['702'], ['701'], [], ['701', '702', '703']])
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((LANE) => folders({ LANE, HOME: '/h' }).pauses),
    ['queue', 'bugs', 'testfix', 'tools'])
})

test('status: what runs, the tests job on one line, the lock on origin, the log', () => {
  const w = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-tests'], files: { 'tests-job.json': '{\n "state": "idle"\n}\n' } })
  status(w)
  assert.deepEqual(w.printed, ['the runner: not running', 'the bug runner: running', 'the tests runner: not running',
    'the tools runner: not running', 'the Refactor runner: not running', 'the tests job: {"state":"idle"}', 'the errors loop: not running',
    'lock on origin: none held', 'line one', 'line two'])
})

test('status says how a runner is held, by whom and why, never "running" while it is held', () => {
  const w = controlWorld({ alive: ['pr-watch-queue', 'pr-watch-bugs', 'pr-watch-testfix', 'pr-watch-tools-runner', 'pr-watch-tests'],
    files: { PAUSED: '2026-10-07T17:00:00\n', 'STOP-tools': '', 'tests-job.json': '{"state": "idle"}' } })
  setWait(w, 'tests', 'paused: GitHub is not answering')
  pause(w, 'tests')                                 // the tests job's own Pause
  w.printed.length = 0
  status(w)
  assert.deepEqual(w.printed.slice(0, 7), ['the runner: paused by you', 'the bug runner: paused by you', 'the tests runner: paused by you',
    'the tools runner: stopped by you', 'the Refactor runner: not running, paused by you', 'the tests job: paused by you', 'the errors loop: not running'])
  assert.ok(!w.printed.some((l) => /running$/.test(l) && /paused|stopped|waiting/.test(l)))
  w.files.delete('PAUSED')
  w.printed.length = 0
  status(w)
  assert.deepEqual(w.printed.slice(2, 4), ['the tests runner: waiting: paused: GitHub is not answering', 'the tools runner: stopped by you'])
})

test("status: who holds the lock on origin, this Mac or another, or that the network keeps it", () => {
  const since = new Date(2026, 9, 7, 17, 30).toISOString().replace(/\.\d+Z$/, 'Z')
  const lockLine = (lock) => {
    const w = controlWorld({ files: { 'origin-lock.json': JSON.stringify({ since, renewed: 1, ...lock }) } })
    status(w)
    return w.printed[7]
  }
  assert.equal(lockLine({ host: 'mac-b', mine: false }), 'another Mac runs the builds: mac-b since 17:30')
  assert.equal(lockLine({ host: 'mac-a', mine: true }), "lock on origin: this Mac's (mac-a) since 17:30")
  assert.equal(lockLine({ host: 'mac-a', mine: true, offline: true }),
    'no network: the lock on origin is not renewed, so no new build starts')
})

test('restart marks each runner that runs, waits in its own session, and leaves the others', () => {
  const none = controlWorld()
  restart(none)
  assert.deepEqual([none.printed, none.started], [['no runner runs: run-queue.sh start starts them'],
    [`pr-watch-tests ${NICE} /t/run-queue.sh tests`]])   // the tests job is started again whenever it is gone
  const w = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-tools-runner', 'pr-watch-watchdog'] })
  restart(w)
  assert.deepEqual(marks(w), ['.restart-pr-watch-bugs', '.restart-pr-watch-tools-runner', '.restarting', 'STOP-bugs', 'STOP-tools'])
  assert.deepEqual(w.killed, ['pr-watch-watchdog'])  // the watchdog on the new files at once: a lane may be stuck
  assert.deepEqual(w.started, [`pr-watch-watchdog ${NICE} /t/run-queue.sh watch`, `pr-watch-tests ${NICE} /t/run-queue.sh tests`,
    'pr-watch-restart LANE= /t/run-queue.sh restart-wait'])
  assert.deepEqual(w.printed, ['restarts after its item: pr-watch-bugs pr-watch-tools-runner'])
})

// The runners end after their items: each its tmux session and its STOP file gone
const endAll = (w) => {
  for (const name of ['pr-watch-queue', 'pr-watch-bugs', 'pr-watch-tools-runner']) w.tmux.delete(name)
  for (const stop of ['STOP', 'STOP-bugs', 'STOP-tools']) w.files.delete(stop)
}

test('restart and restart-wait start the tests job when it is gone, never one you turned off', () => {
  const gone = controlWorld({ alive: ['pr-watch-bugs'] })
  restart(gone)
  assert.deepEqual(gone.started.map((s) => s.split(' ')[0]), ['pr-watch-tests', 'pr-watch-restart'])
  const off = controlWorld({ alive: ['pr-watch-bugs'], files: { '.off-pr-watch-tests': '' } })
  restart(off)
  assert.deepEqual(off.started.map((s) => s.split(' ')[0]), ['pr-watch-restart'])
  off.tmux.delete('pr-watch-bugs')
  off.files.delete('STOP-bugs')
  restartWait(off)
  assert.ok(!off.has('pr-watch-tests'))
  const later = controlWorld({ files: { '.restart-pr-watch-bugs': '' } })
  restartWait(later)                                // the job went while the restart waited: it starts too
  assert.ok(later.has('pr-watch-tests'))
})

test('restart starts the errors loop again on the new files, never one that is gone', () => {
  const w = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-errors'] })
  restart(w)
  assert.deepEqual(w.killed, ['pr-watch-errors'])
  assert.ok(w.started.some((s) => s.startsWith('pr-watch-errors ')))
  const off = controlWorld({ alive: ['pr-watch-bugs'] })
  restart(off)
  assert.ok(!off.started.some((s) => s.startsWith('pr-watch-errors ')))
})

test('restart starts the health loop again on the new files, never one that is gone', () => {
  const w = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-health'] })
  restart(w)
  assert.deepEqual(w.killed, ['pr-watch-health'])
  assert.ok(w.started.some((s) => s.startsWith('pr-watch-health ')))
  const off = controlWorld({ alive: ['pr-watch-bugs'] })
  restart(off)
  assert.ok(!off.started.some((s) => s.startsWith('pr-watch-health ')))
})

test('start-tests starts the tests job, whatever turned it off', () => {
  const w = controlWorld({ files: { '.off-pr-watch-tests': '' } })
  startTests(w)
  assert.ok(w.has('pr-watch-tests') && !w.there('.off-pr-watch-tests'))
  assert.deepEqual(w.printed, ['the tests job runs: tmux attach -t pr-watch-tests'])
})

test('restart leaves a runner you stopped after its item: no mark, and restart-wait never starts it', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-queue', 'pr-watch-bugs'], files: { 'STOP-bugs': '' } })
  restart(w)
  assert.deepEqual(marks(w), ['.restart-pr-watch-queue', '.restarting', 'STOP', 'STOP-bugs'])
  assert.deepEqual(w.printed, ['restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs'])
  endAll(w)
  restartWait(w)
  assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-restart', 'pr-watch-queue', 'pr-watch-watchdog'])
})

test('the tools runner restarting itself while you stopped it stays stopped; all stopped: no wait at all', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-bugs', 'pr-watch-tools-runner'], files: { 'STOP-bugs': '', 'STOP-tools': '' } })
  restart(w)
  assert.deepEqual(marks(w), ['STOP-bugs', 'STOP-tools'])
  assert.deepEqual([w.started, w.printed], [[], ['stays stopped: pr-watch-bugs pr-watch-tools-runner']])
})

test('a second restart keeps the runners the first one marked: their STOP files are the restart\'s', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-bugs', 'pr-watch-tools-runner'] })
  restart(w)
  restart(w)                                        // the next tools ship, while both are still on their items
  assert.deepEqual(marks(w), ['.restart-pr-watch-bugs', '.restart-pr-watch-tools-runner', '.restarting', 'STOP-bugs', 'STOP-tools'])
  assert.deepEqual(w.printed.at(-1), 'restarts after its item: pr-watch-bugs pr-watch-tools-runner')
})

test('a restart while an earlier restart still waits starts the wait again, on the new files', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-queue', 'pr-watch-restart', 'pr-watch-testfix'],
    files: { '.restart-pr-watch-queue': '', STOP: '', '.restarting': '' } })   // 2026-10-22: the wait of 11:49 knew no
  restart(w)                                        // tests runner, so at 12:56 it dropped its mark and never started it
  assert.deepEqual(w.killed, ['pr-watch-restart'])
  assert.deepEqual(w.started, ['pr-watch-restart LANE= /t/run-queue.sh restart-wait'])
  assert.deepEqual(marks(w), ['.restart-pr-watch-queue', '.restart-pr-watch-testfix', '.restarting', 'STOP', 'STOP-testfix'])
})

test('stop-bugs while a restart waits: the bug runner loses its mark and stays stopped', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-bugs', 'pr-watch-tools-runner'] })
  restart(w)
  stopAfter(w, 'stop-bugs')
  assert.deepEqual(marks(w), ['.restart-pr-watch-tools-runner', '.restarting', 'STOP-bugs', 'STOP-tools'])
  endAll(w)
  restartWait(w)
  assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-restart', 'pr-watch-tools-runner', 'pr-watch-watchdog'])
})

test('restart-wait leaves a mark a stop took away after it listed the marks: never written again, never started', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-bugs'], files: { 'STOP-bugs': '' } })
  const listed = ['.restart-pr-watch-bugs', '.restart-pr-watch-queue']   // listed before stop and stop-bugs took them
  w.named = () => listed.splice(0)
  restartWait(w)
  assert.deepEqual([marks(w), w.started.map((s) => s.split(' ')[0])], [['STOP-bugs'], ['pr-watch-watchdog']])
})

test('unwatch forgets what the watchdog saw; a restart leaves a watchdog you turned off', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-watchdog', 'pr-watch-bugs'], files: { '.watchdog-up': '' }, marks: { runner: { seen: '12\n' } } })
  turnOff(w, 'unwatch')
  assert.deepEqual([w.laneMark('runner', 'seen'), 'watchdog' in holdsOf(w).holds.waiting], ['', true])
  restart(w)
  w.files.delete('STOP-bugs')                       // the bug runner ended after its item
  w.tmux.delete('pr-watch-bugs')
  restartWait(w)
  assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-restart', 'pr-watch-bugs'])
})

test('restart does nothing while stopped by the dev board', () => {
  const w = controlWorld({ alive: ['pr-watch-queue'], files: { STOPPED: '2026-10-07T18:02:00 now\n' } })
  restart(w)
  assert.deepEqual(w.printed, ['stopped by you: start starts everything on the new files'])
  assert.deepEqual(marks(w), [])
})

test('restart-wait starts each runner again once it ended, then the watchdog on the new files', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-queue', 'pr-watch-watchdog'],
    files: { '.restart-pr-watch-queue': '', '.restart-pr-watch-tools-runner': '', '.restarting': '', STOP: '', 'STOP-tools': '' } })
  const kill = w.kill
  w.sleep = (s) => {                                // the feature runner ends at the first wait
    w.slept.push(s)
    kill('pr-watch-queue')
  }
  restartWait(w)
  assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-tools-runner', 'pr-watch-queue', 'pr-watch-watchdog'])
  assert.deepEqual(w.slept, [3])
  assert.deepEqual(marks(w), [])
  assert.deepEqual(w.killed, ['pr-watch-queue', 'pr-watch-watchdog'])
})

test('resume adds the time the tools build was held to its record; none while another Pause still holds it', () => {
  const flight = JSON.stringify({ item: 'x', stage: 'build', held: { build: 60 } })
  const w = controlWorld({ files: { 'PAUSED-tools': '2026-10-07T17:32:00\n', 'tools-flight.json': flight } })   // now 18:02
  resume(w, 'tools')
  assert.deepEqual(JSON.parse(w.files.get('tools-flight.json')).held, { build: 60 + 1800 })
  const both = controlWorld({ files: { PAUSED: '2026-10-07T17:32:00\n', 'PAUSED-tools': '2026-10-07T17:40:00\n', 'tools-flight.json': flight } })
  resume(both, 'tools')                              // the top line's Pause ends with it: the time from the earlier one
  assert.deepEqual(JSON.parse(both.files.get('tools-flight.json')).held, { build: 60 + 1800 })
  const other = controlWorld({ files: { PAUSED: '2026-10-07T17:32:00\n', 'tools-flight.json': flight } })
  resume(other, 'bugs')                              // tools is paused on its own now: its clock goes on stopped
  assert.deepEqual(JSON.parse(other.files.get('tools-flight.json')).held, { build: 60 })
})

test('six builds at once: the runners are the feature, bug, tests, tools and two Refactor runners, start starts those six, no seventh', () => {
  assert.deepEqual(RUNNERS.map((r) => r.name), ['pr-watch-queue', 'pr-watch-bugs', 'pr-watch-testfix', 'pr-watch-tools-runner', 'pr-watch-refactor', 'pr-watch-refactor-2'])
  const w = controlWorld()
  startAll(w, '')
  const runners = w.started.filter((c) => c.includes('run-queue.sh loop') || c.includes('tools-runner.sh loop'))
  assert.equal(runners.length, 6)
  assert.deepEqual(w.started.map((c) => c.split(' ')[0]).filter((n) => RUNNERS.some((r) => r.name === n)),
    ['pr-watch-bugs', 'pr-watch-testfix', 'pr-watch-tools-runner', 'pr-watch-refactor', 'pr-watch-refactor-2', 'pr-watch-queue'])
  const again = w.started.length
  startAll(w, '')                                   // every one runs now: none starts again, no seventh
  assert.equal(w.started.length, again)
})

test('start-bugs starts the bug runner alone, its STOP file gone', () => {
  const w = controlWorld({ files: { 'STOP-bugs': '', STOP: '' } })
  startOne(w, 'start-bugs')
  assert.deepEqual(w.started, [`pr-watch-bugs LANE=bugs FIRST= ${NICE} /t/run-queue.sh loop`])
  assert.deepEqual(marks(w), ['STOP'])              // the others' files stay
  assert.deepEqual(w.printed, ['the bug runner runs: tmux attach -t pr-watch-bugs'])
})

test('the second Refactor builder starts with the runners, unless sessions.json says one builder; its key is the Refactor lane', () => {
  const w = controlWorld()
  startAll(w, '')
  assert.ok(w.started.includes(`pr-watch-refactor-2 LANE=refactor BUILDER=2 FIRST= ${NICE} /t/run-queue.sh loop`))
  const one = controlWorld({ files: { 'sessions.json': '{"refactor":{"builders":1}}' } })
  startAll(one, '')
  assert.ok(!one.tmux.has('pr-watch-refactor-2'))
  assert.equal(keyOf('pr-watch-refactor-2'), 'refactor')
  const only = controlWorld()
  startOne(only, 'start-refactor')
  assert.ok(only.tmux.has('pr-watch-refactor') && only.tmux.has('pr-watch-refactor-2'))
  stopAfter(only, 'stop-refactor')
  assert.deepEqual(marks(only), ['STOP-refactor'])
})

test('the restart starts each Refactor builder again once its own item ended', () => {
  const [one, two] = ['pr-watch-refactor', 'pr-watch-refactor-2']
  const w = controlWorld({ alive: [one, two], files: { '.restart-pr-watch-refactor': '', '.restart-pr-watch-refactor-2': '', 'STOP-refactor': '' } })
  w.sleep = (s) => {
    w.slept.push(s)
    if (w.slept.length === 1) w.tmux.delete(one)          // builder 1 ends first (it started again: the shared stop goes)
    else w.tmux.delete(two)                                 // builder 2 ends at its own item
  }
  restartWait(w)
  const names = w.started.map((c) => c.split(' ')[0]).filter((n) => n.startsWith('pr-watch-refactor'))
  assert.deepEqual(names, [one, two], 'each once, builder 1 first')
  assert.equal(w.slept.length, 2, 'builder 2 kept its mark while builder 1 started again')
  assert.deepEqual(marks(w).filter((m) => m.startsWith('.restart-')), [])
})

test('a runner started by hand drops its restart mark', () => {
  const w = controlWorld({ files: { '.restart-pr-watch-bugs': '' } })
  assert.equal(startRunner(w, 'pr-watch-bugs'), true)
  assert.equal(w.there('.restart-pr-watch-bugs'), false)
  const second = controlWorld({ files: { '.restart-pr-watch-refactor-2': '' } })
  startRunner(second, 'pr-watch-refactor-2', 'abc1234')
  assert.ok(second.started[0].includes('FIRST=abc1234'), second.started[0])
})
