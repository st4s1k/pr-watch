// The switches (runner/ts/control.ts) and the restart (restart.ts) on a made-up world: start starts each loop that does
// not run, in order, the runners with their STOP files gone; a feature runner that runs is said; stop, stop-bugs and
// stop-tools; the loops turned off; Pause ends the runners' sessions; status; the restart marks only the runners that
// run and waits in its own tmux session, the watchdog again at once; restart-wait starts each again once it ended,
// never twice, then the watchdog, unless turned off; stop-tests marks the tests job off for the watchdog, start turns
// it on; unwatch forgets what the watchdog saw.
// The bash side: devboard/tests/test_restart.py and test_stop.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pause, resume, startAll, status, stopAfter, turnOff } from '../control.ts'
import { restart, restartWait } from '../restart.ts'
import { controlWorld, marks } from './controlkit.mjs'

const NICE = 'nice -n 10 caffeinate -i'

test('start starts each loop that does not run, in order, the runners with their STOP files gone', () => {
  const w = controlWorld({ alive: ['pr-watch-health'], files: { STOP: '', 'STOP-tools': '', '.restarting': '' } })
  startAll(w, 'abc1234')
  assert.deepEqual(w.started, [`pr-watch-watchdog ${NICE} /t/run-queue.sh watch`,
    'pr-watch-errors nice -n 10 /t/run-queue.sh errors', `pr-watch-tests ${NICE} /t/run-queue.sh tests`,
    `pr-watch-bugs LANE=bugs FIRST= ${NICE} /t/run-queue.sh loop`, `pr-watch-tools-runner LANE=tools ${NICE} /t/runner/tools-runner.sh loop`,
    `pr-watch-queue FIRST=abc1234 ${NICE} /t/run-queue.sh loop`])
  assert.deepEqual(marks(w), [])                    // no restart waits: its mark goes too
  assert.deepEqual(w.printed, ['started: tmux attach -t pr-watch-queue (log: /t/state/queue.log)'])
})

test('start with the feature runner running says so; a restart that waits keeps its mark', () => {
  const w = controlWorld({ alive: ['pr-watch-queue', 'pr-watch-restart'], files: { STOP: '', '.restarting': '' } })
  startAll(w, '')
  assert.deepEqual(w.printed, ['already running: tmux attach -t pr-watch-queue'])
  assert.deepEqual(marks(w), ['.restarting', 'STOP'])
})

test('stop, stop-bugs and stop-tools touch their STOP files; the loops are turned off by name', () => {
  const w = controlWorld({ alive: ['pr-watch-tests'] })
  stopAfter(w, 'stop-tools')
  assert.deepEqual(marks(w), ['STOP-tools'])
  stopAfter(w, 'stop')
  assert.deepEqual(marks(w), ['STOP', 'STOP-bugs', 'STOP-tools'])
  turnOff(w, 'stop-tests')
  turnOff(w, 'unwatch')
  assert.deepEqual(w.killed, ['pr-watch-tests', 'pr-watch-watchdog'])
  assert.deepEqual(w.printed.slice(-2), ['the tests job is off (start turns it on)', 'the watchdog is off (start turns it on)'])
  assert.ok(w.there('.off-pr-watch-tests'))         // the watchdog leaves it off
  startAll(w, '')
  assert.ok(!w.there('.off-pr-watch-tests') && w.has('pr-watch-tests'))   // start turns it on
})

test('Pause writes when, ends each runner session by its pid and says so; Resume takes it away', () => {
  const w = controlWorld()
  w.pidsOf = ['701', '702']
  pause(w)
  assert.equal(w.read('PAUSED'), '2026-10-07T18:02:00\n')
  assert.deepEqual(w.ended, ['701', '702'])
  assert.deepEqual(w.said, ['paused by you: the Claude sessions stop now and go on at Resume'])
  resume(w)
  assert.equal(w.there('PAUSED'), false)
  assert.deepEqual(w.printed, ['paused', 'resumed (each runner goes on once the health check is green)'])
})

test('status: what runs, the tests job on one line, the log', () => {
  const w = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-tests'], files: { 'tests-job.json': '{\n "state": "idle"\n}\n' } })
  status(w)
  assert.deepEqual(w.printed, ['not running', 'bug runner: running', 'tools runner: not running',
    'tests job: {"state":"idle"}', 'errors loop: not running', 'line one', 'line two'])
})

test('restart marks each runner that runs, waits in its own session, and leaves the others', () => {
  const none = controlWorld()
  restart(none)
  assert.deepEqual([none.printed, none.started], [['no runner runs: run-queue.sh start starts them'], []])
  const w = controlWorld({ alive: ['pr-watch-bugs', 'pr-watch-tools-runner', 'pr-watch-watchdog'] })
  restart(w)
  assert.deepEqual(marks(w), ['.restart-pr-watch-bugs', '.restart-pr-watch-tools-runner', '.restarting', 'STOP-bugs', 'STOP-tools'])
  assert.deepEqual(w.killed, ['pr-watch-watchdog'])  // the watchdog on the new files at once: a lane may be stuck
  assert.deepEqual(w.started, [`pr-watch-watchdog ${NICE} /t/run-queue.sh watch`,
    'pr-watch-restart LANE= /t/run-queue.sh restart-wait'])
  assert.deepEqual(w.printed, ['restarts after its item: pr-watch-bugs pr-watch-tools-runner'])
})

test('unwatch forgets what the watchdog saw; a restart leaves a watchdog you turned off', () => {
  const w = controlWorld({ alive: ['pr-watch-watchdog', 'pr-watch-bugs'], files: { '.watchdog-seen-runner': '12\n', '.watchdog-up': '' } })
  turnOff(w, 'unwatch')
  assert.deepEqual([w.there('.watchdog-seen-runner'), w.there('.off-pr-watch-watchdog')], [false, true])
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
  const w = controlWorld({ alive: ['pr-watch-queue', 'pr-watch-watchdog'],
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

test('restart-wait lets be a runner that runs on without its STOP file, after two looks; a doctor at work keeps the watchdog', () => {
  const w = controlWorld({ alive: ['pr-watch-tools-runner', 'pr-watch-watchdog'], files: { '.restart-pr-watch-tools-runner': '' } })
  w.running = () => true                            // a doctor session works
  restartWait(w)
  assert.deepEqual([w.slept, w.started, w.killed], [[3], [], []])
  assert.deepEqual(marks(w), [])
})
