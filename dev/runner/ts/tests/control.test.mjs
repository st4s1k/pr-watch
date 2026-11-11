// The switches node keeps (runner/ts/control.ts) and the restart (restart.ts) on a made-up world: start starts each loop that does
// not run, in order, the runners with their STOP files gone; a feature runner that runs is said; the restart marks only the
// runners that run and waits in its own tmux session, the watchdog again at once, and leaves one you stopped after its item
// or turned off; restart-wait starts each again once it ended, never twice, then the watchdog. Pause, Resume, status, Start
// and Stop of one runner and the loops' off switches run in Rust: board-window/tests/control.rs.
// The bash side: stopreal.test.mjs, and toolsreal.test.mjs (the restart after runner files).
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { OFF_WHY } from '../../../devboard/hooks/reader/holds.ts'
import { holdsOf, keyOf, RUNNERS, setWait, startAll, startRunner } from '../control.ts'
import { restart, restartWait } from '../restart.ts'
import { folders } from '../world.mjs'
import { controlWorld, marks } from './controlkit.mjs'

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

test("each runner's lane names its Pause", () => {
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((LANE) => folders({ LANE, HOME: '/h' }).pauses), ['queue', 'bugs', 'testfix', 'tools'])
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

test('restart-wait leaves a mark a stop took away after it listed the marks: never written again, never started', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-bugs'], files: { 'STOP-bugs': '' } })
  const listed = ['.restart-pr-watch-bugs', '.restart-pr-watch-queue']   // listed before stop and stop-bugs took them
  w.named = () => listed.splice(0)
  restartWait(w)
  assert.deepEqual([marks(w), w.started.map((s) => s.split(' ')[0])], [['STOP-bugs'], ['pr-watch-watchdog']])
})

test('a restart leaves a watchdog you turned off', () => {
  const w = controlWorld({ alive: ['pr-watch-tests', 'pr-watch-watchdog', 'pr-watch-bugs'], files: { '.watchdog-up': '' }, })
  setWait(w, 'watchdog', OFF_WHY)                  // as the Rust unwatch turns it off
  assert.ok('watchdog' in holdsOf(w).holds.waiting)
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

test('the second Refactor builder starts with the runners, unless sessions.json says one builder; its key is the Refactor lane', () => {
  const w = controlWorld()
  startAll(w, '')
  assert.ok(w.started.includes(`pr-watch-refactor-2 LANE=refactor BUILDER=2 FIRST= ${NICE} /t/run-queue.sh loop`))
  const one = controlWorld({ files: { 'sessions.json': '{"refactor":{"builders":1}}' } })
  startAll(one, '')
  assert.ok(!one.tmux.has('pr-watch-refactor-2'))
  assert.equal(keyOf('pr-watch-refactor-2'), 'refactor')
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
