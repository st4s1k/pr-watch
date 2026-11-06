// The watchdog's groom look (runner/ts/groomtick.ts): it asks the Rust code check (prw-dev run groom-check tick) each look and
// starts the model sweep in a tmux session of its own when the check says one is due; not twice, not while the runners
// are held. Made-up worlds. Run:
//   node --no-warnings --test runner/ts/tests/groomtick.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { groomLook, SWEEP } from '../groomtick.ts'

function world(said, { held = false, running = false } = {}) {
  const w = { t: '/t', asked: 0, started: [], lines: [] }
  return Object.assign(w, {
    groomTick: () => {
      w.asked++
      return said
    },
    held: () => held,
    has: (name) => running && name === SWEEP,
    start: (name, command) => w.started.push([name, command]),
    say: (line) => w.lines.push(line),
  })
}

test('a daily sweep due: it starts in its own tmux session and queue.log says so', () => {
  const w = world('1 flagged, 0 other notes\nsweep due: daily')
  groomLook(w)
  assert.deepEqual(w.started, [[SWEEP, '/t/run-queue.sh groom sweep']])
  assert.deepEqual(w.lines, ['watchdog: groom: a daily sweep is due, started'])
})

test('a weekly sweep due is started the same way', () => {
  const w = world('sweep due: weekly')
  groomLook(w)
  assert.equal(w.started.length, 1)
  assert.match(w.lines[0], /weekly/)
})

test('nothing due, or the check silent: nothing started', () => {
  for (const said of ['', '3 flagged, 0 other notes']) {
    const w = world(said)
    groomLook(w)
    assert.equal(w.asked, 1)
    assert.deepEqual([w.started, w.lines], [[], []])
  }
})

test('a sweep running already, or the runners held: not started again', () => {
  for (const opts of [{ running: true }, { held: true }]) {
    const w = world('sweep due: daily', opts)
    groomLook(w)
    assert.deepEqual(w.started, [])
  }
})
