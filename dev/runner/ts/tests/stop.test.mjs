// Stop and Start (runner/ts/stop.ts) on a made-up world: Stop writes STOPPED and starts its end in its own tmux
// session; After the current items tells each runner to end after its item; a wrong way says how; Stop now waits for a
// push or a tools merge under way, said once, then every loop ends and only the runners' sessions; After the current
// items waits for each loop to end by itself; the queue a killed build took is pushed; a build's uncommitted work is
// kept; the tools' In flight cleared; the lock on origin let go once every loop ended; Start lets an end that runs finish, then the stop and the STOP files go (every Pause stays).
// The bash side: stopreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { held } from '../../../devboard/hooks/reader/holds.ts'
import { holdsOf } from '../control.ts'
import { endAll, startAgain, stopAll, stopWait, underWay } from '../stop.ts'
import { controlWorld, marks } from './controlkit.mjs'

const LOOPS = ['pr-watch-queue', 'pr-watch-bugs', 'pr-watch-testfix', 'pr-watch-tools-runner', 'pr-watch-refactor', 'pr-watch-tests', 'pr-watch-errors',
  'pr-watch-watchdog']

// The switches' made-up world with Stop's own: the processes alive, the runners' sessions, the work kept
function stopWorld(opts = {}) {
  const w = controlWorld(opts)
  return Object.assign(w, {
    work: (name) => '/home/code/pr-watch-work/' + name,
    living: new Set(opts.living ?? []),
    sessions: opts.sessions ?? [], kept: [], testsJobOff: 0, cleared: 0, freed: [],
    alive: (pid) => w.living.has(pid),
    takeSessions: () => w.sessions,
    keepWork: (dir, name, why) => {
      w.kept.push(`${dir} ${name} · ${why}`)
      return dir.endsWith('/dev') ? { branch: `stopped/${name}-20261007-180300`, ok: true } : null
    },
    testsOff: () => w.testsJobOff++,
    clearFlight: () => w.cleared++,
    freeOrigin: () => w.freed.push([...w.tmux]),     // the tmux sessions still there as it is let go
  })
}

test('Stop now writes STOPPED, says so and starts its end in its own tmux session', () => {
  const w = stopWorld()
  assert.equal(stopAll(w, 'now'), 0)
  assert.equal(w.read('STOPPED'), '2026-10-07T18:02:00 now\n')
  assert.deepEqual(w.started, ['pr-watch-stop LANE= /t/run-queue.sh stop-wait'])
  assert.deepEqual(marks(w), [])
  assert.deepEqual(w.said, ['Stop pressed (now): a push, a release or a tools merge under way finishes, then everything ends'])
  assert.deepEqual(w.printed, ['stopping now (state/STOPPED)'])
})

test('After the current items tells each runner to end after its item; a wrong way says how; ended says so', () => {
  const w = stopWorld()
  stopAll(w, 'after')
  assert.deepEqual(marks(w), ['STOP', 'STOP-bugs', 'STOP-refactor', 'STOP-testfix', 'STOP-tools'])
  assert.equal(stopAll(stopWorld(), 'soon'), 2)
  const ended = stopWorld({ files: { STOPPED: '2026-10-07T18:02:00 now\nending\nended 2026-10-07T18:03:00\n' } })
  assert.equal(stopAll(ended, 'now'), 0)
  assert.deepEqual([ended.printed, ended.started], [['stopped already: run-queue.sh start starts everything'], []])
})

test('a push and a tools merge under way are named; a lock whose holder is gone is not', () => {
  const w = stopWorld({ living: ['41'], files: { '.ship.lock/pid': '41\n', '.tools-land.lock/pid': '42\n' } })
  assert.equal(underWay(w), 'a push or release under way')
  w.living.add('42')
  assert.equal(underWay(w), 'a push or release, a tools merge under way')
})

test('Stop now waits for the push, said once, then every loop ends and only the runners sessions', () => {
  const w = stopWorld({ living: ['41', '701'], sessions: ['701'],
    files: { STOPPED: '2026-10-07T18:02:00 now\n', '.ship.lock/pid': '41\n', '.restart-pr-watch-bugs': '', '.restarting': '' } })
  w.sleep = (s) => {                                // the push ends after two looks
    w.slept.push(s)
    if (w.slept.length === 2) w.living.delete('41')
  }
  w.end = (pid) => {
    w.ended.push(pid)
    w.living.delete(pid)
  }
  stopWait(w)
  assert.deepEqual(w.read('STOPPED').split('\n').slice(1, 3), ['waits: a push or release under way', 'ending'])
  assert.match(w.read('STOPPED'), /\nended 2026-10-07T18:02:00\n$/)
  assert.deepEqual(w.killed, ['pr-watch-restart', ...LOOPS, 'pr-watch-health'])   // a restart first: it starts nothing
  assert.deepEqual(marks(w), [])
  assert.deepEqual(w.ended, ['701'])
  assert.deepEqual([w.said[0], w.said.at(-1)], ['waits: a push or release under way',
    'everything ended (stopped by you); Start (run-queue.sh start) starts it all again'])
  assert.equal(w.testsJobOff, 1)
})

test('After the current items waits for each loop to end by itself', () => {
  const w = stopWorld({ alive: ['pr-watch-tests', 'pr-watch-errors'], files: { STOPPED: '2026-10-07T18:02:00 after\n' } })
  w.sleep = (s) => {
    w.slept.push(s)
    w.tmux.clear()
  }
  stopWait(w)
  assert.deepEqual(w.read('STOPPED').split('\n')[1], 'waits: the tests job, the errors loop, on their items')
  assert.deepEqual(w.slept, [5])
})

test('a Start meanwhile ends the wait with nothing ended', () => {
  const w = stopWorld({ alive: ['pr-watch-tests'], files: { STOPPED: '2026-10-07T18:02:00 after\n' } })
  w.sleep = () => w.remove('STOPPED')
  stopWait(w)
  assert.deepEqual(w.killed, ['pr-watch-restart'])
})

test('the end keeps each build folder work and clears the tools In flight', () => {
  const w = stopWorld({ alive: [...LOOPS, 'pr-watch-health'], files: { STOPPED: '2026-10-07T18:02:00 now\n',
    'tools-flight.json': '{\n "by": "runner",\n "stage": "check"\n}\n' } })
  endAll(w)
  const folders = ['/home/code/pr-watch-work/dev dev', '/home/code/pr-watch-work/bugs bugs',
    '/home/code/pr-watch-work/testfix testfix', '/home/code/pr-watch-work/refactor refactor', '/home/code/pr-watch-work/fix fix',
    '/home/code/pr-watch-work/bugfix bugfix', '/home/code/pr-watch-work/testfix-fix testfix-fix',
    '/home/code/pr-watch-work/refactor-fix refactor-fix', '/home/code/pr-watch-work/tools tools']
  assert.deepEqual(w.kept, folders.map((kept) => `${kept} · Stopped by you`))
  assert.ok(w.said.includes('kept what dev had uncommitted: branch stopped/dev-20261007-180300'))
  assert.equal(w.cleared, 1)
  assert.deepEqual(w.freed, [[]])                   // let go once, after every loop ended (the health loop renews it)
  const merged = stopWorld({ files: { STOPPED: 'x now\n', 'tools-flight.json': '{"by": "runner", "stage": "live"}' } })
  endAll(merged)
  assert.equal(merged.cleared, 0)                   // merged: it waits for the restart, not built again
})

test('Start lets an end that runs finish first, then the stop and the STOP files go, every Pause stays', () => {
  const w = stopWorld({ files: { STOPPED: '2026-10-07T18:02:00 now\nending\n', STOP: '', 'STOP-bugs': '', 'STOP-tools': '',
    PAUSED: '', 'PAUSED-bugs': '', 'PAUSED-tools': '' } })
  w.sleep = (s) => {
    w.slept.push(s)
    if (w.slept.length === 2) w.append('STOPPED', 'ended 2026-10-07T18:03:00')
  }
  startAgain(w)
  assert.deepEqual(w.slept, [1, 1])
  assert.deepEqual([marks(w), w.there('STOPPED')], [['PAUSED', 'PAUSED-bugs', 'PAUSED-tools'], false])
  assert.deepEqual(w.killed, ['pr-watch-stop'])
  assert.deepEqual(w.said, ['Start pressed: everything starts again'])
})

test('run-queue.sh stop is Stop after: one state, every runner stopped by you in the holds, Start clears them', () => {
  const w = stopWorld()
  stopAll(w, 'after')
  const { holds, stopped } = holdsOf(w)
  assert.deepEqual(Object.keys(holds.stopped).sort(), ['app', 'bugs', 'refactor', 'tests', 'tools'])
  assert.deepEqual(['app', 'bugs', 'tests', 'tools', 'refactor'].map((id) => held(holds, '', id)), Array(5).fill({ held: 'stopped', by: 'you', why: '' }))
  assert.deepEqual(held(holds, stopped, 'errors'), { held: 'stopped', by: 'you', why: '' })   // the loops end with it
  w.append('STOPPED', 'ended 2026-10-07T18:03:00')
  startAgain(w)
  assert.deepEqual([holdsOf(w).holds.stopped, w.there('STOPPED')], [{}, false])
})
