// What is left of Stop on the bash and node side (node's waits.ts and hold.ts), run for real in a temp HOME (homekit.mjs; tmux a
// fake that starts nothing): while stopping now no Claude session and no push starts; Start (Rust: board-window/src/control/) ends
// the stop and keeps every Pause. Stop itself runs in Rust too: board-window/tests/control.rs. It was devboard/tests/test_stop.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readdirSync } from 'node:fs'
import { test } from 'node:test'
import { home, read, write } from './homekit.mjs'

const SLOW = 60                                      // seconds a wait gets on a busy Mac (a load of 30: node over 2 s to start)

const nap = (ms) => new Promise((done) => setTimeout(done, ms))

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
  h.killed = () => h.tmux().split('\n').filter((l) => l.startsWith('kill-session')).map((l) => l.split(' -t ')[1].replace(/^=/, ''))
  return h
}

test('while stopping now no session and no push starts; Start ends the stop and keeps every Pause', async (it) => {
  const h = stopHome(it)
  write(h.state('STOPPED'), '2026-10-07T18:02:00 now\n')
  const waits = [h.spawn('/bin/bash', ['-c', 'T="$PWD"; . runner/ts.sh; run_node "$@"', 'part', 'ready']),
    h.spawn('/bin/bash', ['./run-queue.sh', 'push', 'abc1234'])]   // the push (Rust: board-window/src/ship/push.rs)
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
