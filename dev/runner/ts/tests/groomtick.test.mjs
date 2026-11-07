// The watchdog's groom look (runner/ts/groomtick.ts): it asks the Rust code check (prw-dev run groom-check tick) each look,
// tells pr-watch-dev the tick's moves and starts in one message, and starts the model sweep in a tmux session of its own
// when the check says one is due; not twice, not while the runners are held. Made-up worlds. Run:
//   node --no-warnings --test runner/ts/tests/groomtick.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { DEV } from '../flow.ts'
import { groomLook, SWEEP } from '../groomtick.ts'

function world(said, { held = false, running = false, told = { status: 'sent', why: '' } } = {}) {
  const w = { t: '/t', asked: 0, started: [], lines: [], told: [] }
  return Object.assign(w, {
    groomTick: () => {
      w.asked++
      return said
    },
    held: () => held,
    has: (name) => running && name === SWEEP,
    start: (name, command) => w.started.push([name, command]),
    say: (line) => w.lines.push(line),
    tell: (name, text) => {
      w.told.push([name, text])
      return told
    },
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

test('a refill due starts the sweep as a daily one does', () => {
  const w = world('1 flagged, 0 other notes\nsweep due: refill')
  groomLook(w)
  assert.deepEqual(w.started, [[SWEEP, '/t/run-queue.sh groom sweep']])
  assert.deepEqual(w.lines, ['watchdog: groom: a refill sweep is due, started'])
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

test("the tick's moves and starts are told to pr-watch-dev in one message", () => {
  const w = world([
    'groom moved: Devtools in Rust: later → queued, its needs are all done',
    'groom started: pr-watch-refactor: its lane holds 2 items',
    'groom could not: start-tools: stopped',
    'rust · Other item: needs x: no such item',
    '1 flagged, 0 other notes',
  ].join('\n'))
  groomLook(w)
  assert.deepEqual(w.told, [[DEV, [
    'groom moved: Devtools in Rust: later → queued, its needs are all done',
    'groom started: pr-watch-refactor: its lane holds 2 items',
    'groom could not: start-tools: stopped',
  ].join('\n')]])
  assert.deepEqual(w.lines, [])
})

test('a tick that moved nothing tells nobody', () => {
  const w = world('rust · Other item: needs x: no such item\n1 flagged, 0 other notes')
  groomLook(w)
  assert.deepEqual(w.told, [])
})

test('an unreached dev chat is said in queue.log', () => {
  const w = world('groom moved: Devtools in Rust: later → queued, its needs are all done', {
    told: { status: 'unreached', why: 'no tmux session' },
  })
  groomLook(w)
  assert.deepEqual(w.lines, ['watchdog: groom: pr-watch-dev not reached (no tmux session)'])
})
