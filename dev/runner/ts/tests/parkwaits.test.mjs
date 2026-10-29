// The watchdog's look at parked items (devboard/hooks/reader/parkwait.ts, runner/ts/parkwaits.ts): each Waits kind met and
// unmet, a Waits nobody can read stays, one line a condition, a refused move tried again. Made-up worlds. Run:
//   node --no-warnings --test runner/ts/tests/parkwaits.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { due, waitLabel } from '../../../devboard/hooks/reader/parkwait.ts'
import { watch } from '../watchdog.ts'
import { parkLook } from '../parkwaits.ts'
import { watchWorld } from './watchkit.mjs'

const facts = (extra = {}) => ({ maintenance: false, done: [], open: [], ...extra })
const parked = (id, ...waits) => ({ lane: 'tools', id, title: `Title of ${id}.`, waits })
const backIds = (items, f) => due(items, f).back.map((b) => b.id)

test('each Waits kind met and unmet', () => {
  const six = [parked('a', 'state machine step 6')]
  assert.deepEqual(backIds(six, facts({ done: ['sm-step6-1'] })), ['a'])
  assert.deepEqual(backIds(six, facts({ done: ['sm-step6'] })), ['a'])
  assert.deepEqual(backIds(six, facts({ done: ['sm-step6-1'], open: ['sm-step6-2'] })), [])
  assert.deepEqual(backIds(six, facts()), [])
  assert.deepEqual(backIds(six, facts({ done: ['sm-step60-1'] })), [])    // step 60 is not step 6
  const m = [parked('m', 'maintenance mode')]
  assert.deepEqual(backIds(m, facts({ maintenance: true })), ['m'])
  assert.deepEqual(backIds(m, facts()), [])
  assert.deepEqual(backIds([parked('w', "the maintainer's word")], facts({ maintenance: true, done: ['sm-step6'] })), [])
})

test('a Waits it cannot read stays parked and is shown', () => {
  const items = [parked('x', 'when it rains'), parked('y', 'maintenance mode', 'when it rains'), parked('z', 'maintenance mode', 'state machine step 6'),
    parked('n')]
  const got = due(items, facts({ maintenance: true }))
  assert.deepEqual(got.back, [])
  assert.deepEqual(got.cant.map((c) => [c.id, c.text]), [['x', 'when it rains'], ['y', 'when it rains']])
  assert.equal(waitLabel(['when it rains']), "can't check 'when it rains'")
  assert.equal(waitLabel(['maintenance mode', 'state machine step 6']), 'waits: maintenance mode; state machine step 6')
  assert.equal(waitLabel([]), '')
  assert.equal(due([items[3]], facts()).back.length + due([items[3]], facts()).cant.length, 0)   // no waits: neither
  const both = due([items[2]], facts({ maintenance: true, done: ['sm-step6-1'] }))
  assert.equal(both.back[0].why, 'maintenance mode and state machine step 6')
})

// A made-up ParkWorld: <unparkAll> answers with the ones it moves (all by default)
function world(items, f, pick = (b) => b) {
  const w = { calls: [], said: [], told: [], sortParked: () => null, parkFacts: () => ({ parked: items, facts: f }) }
  w.unparkAll = (back) => {
    w.calls.push(back.map((b) => b.id))
    return pick(back)
  }
  w.say = (line) => w.said.push(line)
  w.tell = (name, text) => w.told.push([name, text])
  return w
}

test('parkLook moves the met items with one line per condition', () => {
  const w = world([parked('a', 'maintenance mode'), parked('b', 'maintenance mode'), parked('c', "the maintainer's word")],
    facts({ maintenance: true }))
  parkLook(w)
  assert.deepEqual(w.calls, [['a', 'b']])
  assert.deepEqual(w.said, ['watchdog: Moved to queue: 2 items (maintenance mode)'])
  assert.deepEqual(w.told, [['pr-watch-dev', 'Moved to queue: 2 items (maintenance mode)']])
  const none = world([parked('a', 'maintenance mode')], facts())
  parkLook(none)
  assert.deepEqual(none.calls, [])
  assert.deepEqual(none.said, [])
  const gone = world([], facts())
  gone.parkFacts = () => null
  parkLook(gone)
  assert.deepEqual(gone.calls, [])
})

test('parkLook says and tells the parked sort\'s line once, and nothing for none', () => {
  const w = world([], facts())
  w.sortParked = () => 'Parked items sorted once: 2 to later'
  parkLook(w)
  assert.deepEqual(w.said, ['watchdog: Parked items sorted once: 2 to later'])
  assert.deepEqual(w.told, [['pr-watch-dev', 'Parked items sorted once: 2 to later']])
  const none = world([], facts())
  parkLook(none)
  assert.deepEqual(none.said, [])
  assert.deepEqual(none.told, [])
})

test('a refused move is not counted and is tried next look', () => {
  const w = world([parked('a', 'maintenance mode'), parked('b', 'maintenance mode')], facts({ maintenance: true }),
    (back) => back.filter((b) => b.id === 'a'))
  parkLook(w)
  assert.deepEqual(w.said, ['watchdog: Moved to queue: 1 item (maintenance mode)'])
  parkLook(w)                                       // b is still parked in the folder: the same look finds it again
  assert.deepEqual(w.calls, [['a', 'b'], ['a', 'b']])
})

test('the watchdog looks at the parked items each look, and a look that throws does not end it', async () => {
  const w = watchWorld({ stopAt: 2 })
  w.parkFacts = () => ({ parked: [parked('a', 'maintenance mode')], facts: facts({ maintenance: true }) })
  w.unparkAll = (back) => back
  assert.equal(await watch(w), 0)
  assert.ok(w.told.some((t) => t.text === 'Moved to queue: 1 item (maintenance mode)'))
  const bad = watchWorld({ stopAt: 2 })
  bad.parkFacts = () => {
    throw new Error('boom')
  }
  assert.equal(await watch(bad), 0)
  assert.deepEqual(bad.said, ['watchdog: parked look failed (boom)'])
})
