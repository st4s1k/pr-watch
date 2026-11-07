// The waits before a Claude session (runner/ts/waits.ts) and the lock (runner/ts/hold.ts) on a made-up world: Pause,
// Stop now and a red health check each hold a session back, said once each and "resumed" after; a held lock goes on
// while stopping now; a loop's STOP ends the wait; a nap 30 s at a time, ended early by its file; a lock taken, waited
// for (what for said once), taken from a holder that is gone, and never while stopping now; who holds it and what for
// kept in it; a runner's own Pause holds only that runner,
// never a loop nor a session that holds the ship lock. The bash side: sessionreal.test.mjs, stopreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { errorsWorld } from '../errorsworld.mjs'
import { hold } from '../hold.ts'
import { sessionWorld } from '../sessionworld.mjs'
import { testsWorld } from '../testsworld.mjs'
import { POLL } from '../macwait.ts'
import { nap, ready, stopsNow } from '../waits.ts'
import { passWorld } from '../waitsworld.mjs'
import { folders } from '../world.mjs'
import { WAITS } from './mackit.mjs'
import { tempDir } from './tempdir.mjs'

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
    macWaits: () => w.at().macs ?? [],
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

test("Stop now is read from STOPPED's first line only", () => {
  assert.equal(stopsNow('2026-10-07T10:00:00 now\n'), true)
  assert.equal(stopsNow('2026-10-07T10:00:00 after\nnow'), false)
  assert.equal(stopsNow('now'), false)                              // no time first
  assert.equal(stopsNow(''), false)
})

test("a runner's own Pause holds that runner only: its next item waits, the other runners' and the loops' do not", (it) => {
  const s = tempDir(it, 'ownpause')
  const at = (LANE) => ({ ...folders({ LANE, HOME: '/h' }), s })   // the real worlds, on state/ in a temp folder
  const runners = () => [passWorld(at(''), '').paused(), passWorld(at('bugs'), '.bugs-idle').paused(),
    passWorld(at('tools'), '.tools-idle').paused()]
  const loops = () => [errorsWorld(at('')).paused(), testsWorld(at('')).paused()]   // the errors loop, the tests job
  const seen = []
  for (const name of ['PAUSED-bugs', 'PAUSED-queue', 'PAUSED']) {
    writeFileSync(join(s, name), '')
    seen.push([...runners(), ...loops()])
  }
  assert.deepEqual(seen, [[false, true, false, false, false], [true, true, false, false, false], [true, true, true, true, true]])
})

test("a session that holds the ship lock finishes first: a runner's own Pause neither ends nor holds it, the top line's does",
  (it) => {
    const s = tempDir(it, 'lockpause')
    writeFileSync(join(s, 'PAUSED-bugs'), '')
    const bugs = { ...folders({ LANE: 'bugs', HOME: '/h' }), s }
    const free = sessionWorld(bugs, s, '')
    const locked = sessionWorld({ ...bugs, held: join(s, '.ship.lock') }, s, '')   // a rebase in its push
    const seen = [free.pauses, free.paused(), locked.pauses, locked.paused()]
    writeFileSync(join(s, 'PAUSED'), '')
    seen.push(locked.paused())
    assert.deepEqual(seen, ['bugs', true, '', false, true])   // '': its pid is no bug runner's to end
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

// A made-up lock: the folder there or not, its pid and note, the pids alive; its holder 41 lets go at the second
// sleep. <steps>: what was written in it, in order; <said>: the waiter's queue.log lines
function lock({ there = false, pid = '', note = '', alive = [] } = {}) {
  const w = {
    there, pid, words: note, slept: [], dropped: 0, steps: [], said: [],
    stopped: () => '',
    say: (line) => w.said.push(line),
    sleep: (s) => {
      w.slept.push(s)
      if (w.slept.length === 2 && w.there && w.pid === '41') w.there = false   // its holder let go
    },
    make: () => (w.there ? false : (w.there = true)),
    mark: (_, p) => { w.pid = p; w.steps.push('pid ' + p) },
    note: (_, words) => { w.words = words; w.steps.push('note ' + words) },
    holder: () => (w.there ? w.pid : ''),
    noted: () => (w.there ? w.words : ''),
    alive: (p) => alive.includes(p),
    drop: () => { w.there = false; w.pid = ''; w.dropped++ },
  }
  return w
}

const QUEUE_CHANGE = { who: 'the runner', what: 'queue change', next: 'pushes the queue change' }

test('a free lock is taken at once: who holds it and what for, then its pid, in it; nothing said', () => {
  const w = lock()
  hold(w, '/s/.ship.lock', '77', QUEUE_CHANGE)
  assert.deepEqual([w.there, w.steps, w.slept, w.said], [true, ['note the runner: queue change', 'pid 77'], [], []])
})

test('a lock held by a live runner is waited for, 5 s at a time, then taken; what for said once, not at each look', () => {
  const w = lock({ there: true, pid: '41', note: 'the bug runner: release v1.154.3', alive: ['41'] })
  hold(w, '/s/.ship.lock', '77', QUEUE_CHANGE)
  assert.deepEqual([w.pid, w.slept], ['77', [5, 5]])
  assert.deepEqual(w.said, ["  waits for the bug runner's release v1.154.3, then pushes the queue change"])
  const long = lock({ there: true, pid: '42', note: 'a doctor: push and release of abc1234', alive: ['42'] })
  long.sleep = (s) => {
    long.slept.push(s)
    if (long.slept.length === 50) long.there = false
  }
  hold(long, '/s/.ship.lock', '77', { who: 'the bug runner', what: 'park of def5678', next: 'pushes the park of def5678' })
  assert.deepEqual([long.slept.length, long.said], [50, ["  waits for a doctor's push and release of abc1234, then pushes the park of def5678"]])
  assert.equal(long.words, 'the bug runner: park of def5678')
})

test('a new holder that took the lock meanwhile is said too; a doctor that waits names itself', () => {
  const w = lock({ there: true, pid: '41', note: 'the bug runner: release v1.154.3', alive: ['41', '43'] })
  w.sleep = (s) => {
    w.slept.push(s)
    if (w.slept.length === 2) Object.assign(w, { pid: '43', words: 'the bug runner: queue change' })   // 41 let go, 43 took it
    if (w.slept.length === 4) w.there = false
  }
  hold(w, '/s/.ship.lock', '77', { who: 'a doctor', what: 'push and release of abc1234', next: 'pushes abc1234 and releases' })
  assert.deepEqual(w.said, ["  a doctor waits for the bug runner's release v1.154.3, then pushes abc1234 and releases",
    "  a doctor waits for the bug runner's queue change, then pushes abc1234 and releases"])
})

test('a holder that wrote no note (started before the notes) is named by its pid', () => {
  const w = lock({ there: true, pid: '41', alive: ['41'] })
  hold(w, '/s/.ship.lock', '77', QUEUE_CHANGE)
  assert.deepEqual(w.said, ["  waits for the lock's holder (pid 41), then pushes the queue change"])
})

test('a lock whose holder is gone is let go and taken, with nothing said', () => {
  const w = lock({ there: true, pid: '41' })
  hold(w, '/s/.ship.lock', '77', QUEUE_CHANGE)
  assert.deepEqual([w.pid, w.dropped, w.slept, w.said], ['77', 1, [], []])
})

test('while stopping now no lock is taken; Stop now coming the moment it was made lets it go again', () => {
  const w = lock()
  let calls = 0
  w.stopped = () => (++calls === 2 ? 'T now' : '')                  // free at the first look, Stop now at the second
  hold(w, '/s/.ship.lock', '77', QUEUE_CHANGE)
  assert.deepEqual([w.there, w.pid, w.dropped, w.slept], [true, '77', 1, [5]])
  const held = lock()
  let sleeps = 0
  held.stopped = () => 'T now'
  held.sleep = () => {
    if (++sleeps === 3) held.stopped = () => ''                     // Start: the stop is over
  }
  hold(held, '/s/.ship.lock', '77', QUEUE_CHANGE)
  assert.deepEqual([sleeps, held.pid], [3, '77'])
})

test('who a lock names: each runner by its lane, a doctor by WHO (its session gives it to the push it runs)', () => {
  assert.deepEqual(['', 'bugs', 'tools'].map((LANE) => folders({ LANE, HOME: '/h' }).who),
    ['the runner', 'the bug runner', 'the tools runner'])
  assert.equal(folders({ LANE: '', WHO: 'a doctor', HOME: '/h' }).who, 'a doctor')
})

test('a paused runner with its STOP ends within one look; one without waits on', () => {
  assert.equal(ready(world({ paused: true, came: true }), '/s/STOP-bugs', ''), false)
  const w = world({ paused: true }, { paused: true }, { paused: true, came: true })
  assert.equal(ready(w, '/s/STOP-bugs', ''), false)
  assert.deepEqual(w.slept, [30, 30])
})

test('a ticket session waits for the Mac: held every 10 s, said once, "goes on" once, then ready', () => {
  const w = world({ macs: [WAITS] }, { macs: [WAITS] }, {})
  assert.equal(ready(w, '', ''), true)
  assert.deepEqual(w.said, ['  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits'])
  assert.deepEqual(w.slept, [POLL, POLL])
})

test('a loop\'s STOP ends a hold, even for a session that has no wait of its own (waitOnly)', () => {
  const w = world({ macs: [WAITS] }, { macs: [WAITS], came: true })
  assert.equal(ready(w, '/s/STOP', '', true), false)
  assert.deepEqual(w.said, ['  holds: ABC-101 waits for the Mac since 13:17'])
})

test('a pause is said first; the hold comes after it, resumed said once', () => {
  const w = world({ paused: true, macs: [WAITS] }, { macs: [WAITS] }, {})
  assert.equal(ready(w, '', ''), true)
  assert.deepEqual(w.said, ['paused by you: no Claude session starts until Resume',
    'resumed: nothing paused, the health check is green', '  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits'])
})

test('a wait by a rule is given to the runner\'s holds, once, and ends with it; yours are no waits', () => {
  const w = world({ red: 'red: GitHub not answering since 09:12' }, { macs: [{ pid: 1, since: Date.parse('2026-10-21T13:17:00Z') / 1000, folder: '/w/API-4817', key: 'API-4817' }] }, {})
  w.gave = []
  w.waiting = (why) => w.gave.push(why)
  assert.equal(ready(w, '', ''), true)
  assert.equal(w.gave.length, 3)
  assert.equal(w.gave[0], 'paused: GitHub not answering since 09:12; goes on by itself when green')
  assert.match(w.gave[1], /^API-4817 waits for the Mac since \d\d:\d\d$/)   // its time is this Mac's
  assert.equal(w.gave[2], '')
  const yours = world({ paused: true }, {})
  yours.gave = []
  yours.waiting = (why) => yours.gave.push(why)
  ready(yours, '', '')
  assert.deepEqual(yours.gave, ['', ''])           // a Pause of yours ends any wait, and is none
})

test('a waiter names since when the holder has the lock', () => {
  const w = lock({ there: true, pid: '41', note: "the Refactor runner: cargo tests of abc1234", alive: ['41'] })
  w.since = () => '13:01'
  hold(w, '/s/.cargo.lock', '77', { who: 'the tools runner', what: 'cargo tests of def5678', next: 'runs cargo tests of def5678' })
  assert.deepEqual(w.said, ["  waits for the Refactor runner's cargo tests of abc1234 (since 13:01), then runs cargo tests of def5678"])
})

test("a Stop on top of a runner's Pause keeps its wait waiting (the 2026-11-03 restart read it as Resume)", (it) => {
  const s = tempDir(it, 'stoppause')
  writeFileSync(join(s, 'PAUSED-bugs'), '')
  const bugs = passWorld({ ...folders({ LANE: 'bugs', HOME: '/h' }), s }, '.bugs-idle')
  writeFileSync(join(s, 'STOPPED'), '2026-11-03T04:20:00 after\n')
  assert.equal(bugs.paused(), true)
})

test('a wait ends at the next look when its item has ended (over)', () => {
  const w = world({ paused: true }, { paused: true })
  let looks = 0
  assert.equal(ready(w, '', '', true, () => looks++ >= 2), false)
  assert.deepEqual(w.slept, [30, 30])
})
