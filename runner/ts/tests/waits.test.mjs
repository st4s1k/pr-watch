// The waits before a Claude session (runner/ts/waits.ts) and the lock (runner/ts/hold.ts) on a made-up world: Pause,
// Stop now and a red health check each hold a session back, said once each and "resumed" after; a held lock goes on
// while stopping now; a loop's STOP ends the wait; a nap 30 s at a time, ended early by its file; a lock taken, waited
// for, taken from a holder that is gone, and never while stopping now. The bash side: devboard/tests/test_session.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { hold } from '../hold.ts'
import { nap, ready, stopsNow } from '../waits.ts'

// A made-up world that changes as it sleeps: <looks>, one a sleep, each what is true at that look ({ paused, stopped,
// red, came }); the last stays
function world(...looks) {
  const w = {
    said: [], slept: [],
    at: () => looks[Math.min(w.slept.length, looks.length - 1)] ?? {},
    stopped: () => w.at().stopped ?? '',
    paused: () => w.at().paused ?? false,
    came: (file) => file !== '' && (w.at().came ?? false),
    red: () => w.at().red ?? null,
    say: (line) => w.said.push(line),
    sleep: (s) => w.slept.push(s),
  }
  return w
}

test('nothing in the way: ready at once, nothing said', () => {
  const w = world({})
  assert.equal(ready(w, '/s/STOP', ''), true)
  assert.deepEqual([w.said, w.slept], [[], []])
})

test('paused, then the health check red, then green: each said once, then resumed', () => {
  const w = world({ paused: true }, { paused: true }, { red: 'red: GitHub not answering since 09:12' }, {})
  assert.equal(ready(w, '', ''), true)
  assert.deepEqual(w.said, ['paused by you: no Claude session starts until Resume',
    'paused: GitHub not answering since 09:12; goes on by itself when green', 'resumed: nothing paused, the health check is green'])
  assert.deepEqual(w.slept, [30, 30, 30])
})

test('Stop now holds a session back unless the runner holds a lock; Stop after the current items does not', () => {
  const now = world({ stopped: '2026-10-07T10:00:00 now\nwaits: a push' }, { came: true })
  assert.equal(ready(now, '/s/STOP', ''), false)                    // a loop's STOP came meanwhile
  assert.deepEqual(now.said, ['Stop now pressed: no Claude session starts'])
  assert.equal(ready(world({ stopped: '2026-10-07T10:00:00 now' }), '', '/s/.ship.lock'), true)
  assert.equal(ready(world({ stopped: '2026-10-07T10:00:00 after' }), '', ''), true)
})

test("Stop now is read from STOPPED's first line only, as stop.sh's stopping_now", () => {
  assert.equal(stopsNow('2026-10-07T10:00:00 now\n'), true)
  assert.equal(stopsNow('2026-10-07T10:00:00 after\nnow'), false)
  assert.equal(stopsNow('now'), false)                              // no time first
  assert.equal(stopsNow(''), false)
})

test("a loop's STOP there already: no wait", () => {
  const w = world({ paused: true, came: true })
  assert.equal(ready(w, '/s/STOP', ''), false)
  assert.deepEqual([w.said, w.slept], [[], []])
})

test('a nap sleeps 30 s at a time, rounded up; its file ends it early; none without a file', () => {
  const w = world({})
  nap(w, 61, '/s/STOP')
  assert.deepEqual(w.slept, [30, 30, 30])
  const early = world({}, {}, { came: true })
  nap(early, 1800, '/s/STOPPED')
  assert.deepEqual(early.slept, [30, 30])
  const none = world({ came: true })
  nap(none, 60, '')
  assert.deepEqual(none.slept, [30, 30])
})

// A made-up lock: the folder there or not, its pid, the pids alive; its holder 41 lets go at the second sleep
function lock({ there = false, pid = '', alive = [] } = {}) {
  const w = {
    there, pid, slept: [], dropped: 0,
    stopped: () => '',
    sleep: (s) => {
      w.slept.push(s)
      if (w.slept.length === 2 && w.there && w.pid === '41') w.there = false   // its holder let go
    },
    make: () => (w.there ? false : (w.there = true)),
    mark: (_, p) => { w.pid = p },
    holder: () => (w.there ? w.pid : ''),
    alive: (p) => alive.includes(p),
    drop: () => { w.there = false; w.pid = ''; w.dropped++ },
  }
  return w
}

test('a free lock is taken at once, its pid in it', () => {
  const w = lock()
  hold(w, '/s/.ship.lock', '77')
  assert.deepEqual([w.there, w.pid, w.slept], [true, '77', []])
})

test('a lock held by a live runner is waited for, 5 s at a time, then taken', () => {
  const w = lock({ there: true, pid: '41', alive: ['41'] })
  hold(w, '/s/.ship.lock', '77')
  assert.deepEqual([w.pid, w.slept], ['77', [5, 5]])
})

test('a lock whose holder is gone is let go and taken', () => {
  const w = lock({ there: true, pid: '41' })
  hold(w, '/s/.ship.lock', '77')
  assert.deepEqual([w.pid, w.dropped, w.slept], ['77', 1, []])
})

test('while stopping now no lock is taken; Stop now coming the moment it was made lets it go again', () => {
  const w = lock()
  let calls = 0
  w.stopped = () => (++calls === 2 ? 'T now' : '')                  // free at the first look, Stop now at the second
  hold(w, '/s/.ship.lock', '77')
  assert.deepEqual([w.there, w.pid, w.dropped, w.slept], [true, '77', 1, [5]])
  const held = lock()
  let sleeps = 0
  held.stopped = () => 'T now'
  held.sleep = () => {
    if (++sleeps === 3) held.stopped = () => ''                     // Start: the stop is over
  }
  hold(held, '/s/.ship.lock', '77')
  assert.deepEqual([sleeps, held.pid], [3, '77'])
})
