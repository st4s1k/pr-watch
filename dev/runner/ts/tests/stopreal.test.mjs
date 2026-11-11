// Stop and Start from run-queue.sh (stop-all now|after, stop-wait, start; runner/ts/stop.ts, the real world in
// stopworld.mjs), run for real in a temp HOME (homekit.mjs; tmux a fake that starts nothing, the processes ended the
// test's own): Stop now writes state/STOPPED and starts its end in tmux pr-watch-stop; the end lets a push under way
// finish (its lock), then every loop ends and every runner session with it, never a process that is not one of
// theirs; while stopping now no Claude session and no push starts; Start ends the stop and keeps every Pause. The parts
// on made-up worlds: stop.test.mjs. It was devboard/tests/test_stop.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, utimesSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { home, read, write } from './homekit.mjs'

const LOOPS = ['pr-watch-queue', 'pr-watch-bugs', 'pr-watch-testfix', 'pr-watch-tools-runner', 'pr-watch-refactor', 'pr-watch-tests',
  'pr-watch-errors', 'pr-watch-watchdog', 'pr-watch-health']
const SLOW = 60                                      // seconds a wait gets on a busy Mac (a load of 30: node over 2 s to start)

const nap = (ms) => new Promise((done) => setTimeout(done, ms))
const ended = (child) => new Promise((done) => (child.exitCode !== null || child.signalCode !== null
  ? done(child.exitCode) : child.once('exit', (code) => done(code))))

// Waits until check() is true, up to SLOW seconds: a look every 0.1 s, never a fixed sleep
async function soon(check, what) {
  for (let i = 0; i < SLOW * 10; i++) {
    if (check()) return
    await nap(100)
  }
  assert.fail(`not within ${SLOW} s: ${what}`)
}

function stopHome(it) {
  const h = home(it)
  h.stopped = () => read(h.state('STOPPED')).split('\n').filter(Boolean)
  h.killed = () => h.tmux().split('\n').filter((l) => l.startsWith('kill-session')).map((l) => l.split(' -t ')[1])
  // A process of the test's own, named <name> in ps (a stand-in for a runner session, a push, someone else's)
  h.process = (name, seconds = 60) => h.spawn('/bin/bash', ['-c', `exec -a "${name}" sleep ${seconds}`])
  return h
}

test('Stop now: STOPPED, its end in tmux pr-watch-stop; the end lets a push finish, then ends every loop and only the ' +
  'runners\' sessions', async (it) => {
  const h = stopHome(it)
  await h.ok(h.runQueue(['stop-all', 'now']))
  assert.match(h.stopped()[0], /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d now$/)
  assert.ok(h.tmux().includes(`new-session -d -s pr-watch-stop LANE= ${h.t}/run-queue.sh stop-wait`), h.tmux())
  assert.ok(h.log().includes('stop: Stop pressed (now)'))
  const pusher = h.process('push')                  // holds the ship lock: a push under way
  write(h.state('.ship.lock/pid'), `${pusher.pid}\n`)
  write(h.state('.restart-pr-watch-bugs'), '')
  const [build, mine, yours, later, agy] = ['claude -p build', 'sleep-not-a-session', 'claude', 'claude -p review', 'agy -p build']
    .map((n) => h.process(n))
  for (const [n, p] of [['1-build', build], ['2-other', mine], ['3-yours', yours], ['4-stale', later], ['5-agy', agy]]) {
    write(join(h.t, 'sessions', `${n}.txt.pid`), `${p.pid}\n`)
  }
  const old = Date.now() / 1000 - 3600              // written an hour before its pid ran this: a pid used again,
  utimesSync(join(h.t, 'sessions', '4-stale.txt.pid'), old, old)   // someone else's "claude -p"
  await nap(300)                                     // each stand-in's name in ps
  const end = h.runQueue(['stop-wait'], { timeout: SLOW })
  await soon(() => h.stopped().includes('waits: a push or release under way'), 'the wait for the push')
  assert.ok(!h.stopped().includes('ending'))         // waits for the push
  pusher.kill('SIGKILL')                             // the push ends
  assert.equal((await end).code, 0, h.log())
  const lines = h.stopped()
  assert.deepEqual(lines.slice(1, 3), ['waits: a push or release under way', 'ending'])
  assert.match(lines[3], /^ended \d{4}-/)
  assert.deepEqual(h.killed(), ['pr-watch-restart', ...LOOPS])   // a restart first: it must start nothing again
  assert.ok(!h.there('.restart-pr-watch-bugs'))
  await ended(build)                                 // the runner's session ended, not kept
  await ended(agy)                                   // an Antigravity session too
  assert.deepEqual([mine, yours, later].map((p) => p.exitCode ?? p.signalCode), [null, null, null])   // anything else never
  assert.deepEqual(readdirSync(join(h.t, 'sessions')).filter((n) => n.endsWith('.pid')), [])
  assert.ok(h.log().includes('stop: everything ended (stopped by you)'))
  assert.match(read(h.state('tests-job.json')), /"state": "off"/)
})

test('while stopping now no session and no push starts; Start ends the stop and keeps every Pause', async (it) => {
  const h = stopHome(it)
  write(h.state('STOPPED'), '2026-10-07T18:02:00 now\n')
  const waits = [h.spawn('/bin/bash', ['-c', 'T="$PWD"; . runner/ts.sh; run_node "$@"', 'part', 'ready']),
    h.spawn('/bin/bash', ['./run-queue.sh', 'push', 'abc1234'])]   // the push in node (push.ts)
  await soon(() => h.log().includes('Stop now pressed: no Claude session starts'), "the session's wait")
  await nap(500)
  assert.deepEqual(waits.map((p) => p.exitCode ?? p.signalCode), [null, null])   // both still wait
  assert.ok(!h.there('.ship.lock'))
  assert.ok(!h.log().includes('stopping'))          // the watchdog's word for a runner's own stop
  for (const p of waits) process.kill(-p.pid, 'SIGKILL')
  const stop = { at: '2026-10-07T18:02:00', why: '' }
  write(h.state('holds.json'), JSON.stringify({ stopped: { app: stop, bugs: stop, tools: stop }, paused: { all: stop.at, bugs: stop.at } }))
  assert.match((await h.ok(h.runQueue(['start']))).out, /started/)
  const holds = JSON.parse(read(h.state('holds.json')))
  assert.deepEqual([Object.keys(holds.paused).sort(), holds.stopped ?? {}], [['all', 'bugs'], {}])   // the Pauses kept, every stop gone
  assert.deepEqual(readdirSync(h.state('')).filter((n) => /^(STOP|PAUSED)/.test(n)).sort(), [])
  assert.ok(h.killed().includes('pr-watch-stop'))   // its end, if it still ran, ends nothing more
  assert.ok(h.log().includes('stop: Start pressed: everything starts again'))
  assert.ok(h.tmux().includes('new-session -d -s pr-watch-queue'))
})
