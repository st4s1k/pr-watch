// Held, by whom, why (devboard/hooks/reader/holds.ts): each hold and each wait gives held()'s answer; the files of
// before still read. The maintainer, 2026-10-27: "one writer keeps it all, one reader answers held, by whom, why".
//   node --test runner/ts/tests/holds.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { held, holdsFrom, holdsRead, HOLDS, OFF_WHY, parseHolds } from '../../../devboard/hooks/reader/holds.ts'

const none = { paused: {}, stopped: {}, waiting: {} }
const of = (part) => ({ ...none, ...part })

test('no hold: running', () => {
  assert.deepEqual(held(none, '', 'bugs'), { held: 'running', by: '', why: '' })
})

test('the top Pause holds the runners, the tests job only its own; a runner\'s own Pause holds that runner', () => {
  const top = of({ paused: { all: '2026-10-27T10:00:00' } })
  assert.equal(held(top, '', 'tools').held, 'paused')
  assert.equal(held(top, '', 'tools').by, 'you')
  assert.equal(held(top, '', 'suite').held, 'running')
  const own = of({ paused: { bugs: '2026-10-27T10:00:00', suite: '' } })
  assert.deepEqual([held(own, '', 'bugs').held, held(own, '', 'app').held, held(own, '', 'suite').held], ['paused', 'running', 'paused'])
})

test('Stop after, stop-<lane> and STOPPED now give stopped by you; a restart gives stopped by a rule', () => {
  const one = of({ stopped: { refactor: { at: 't', why: '' } } })
  assert.deepEqual([held(one, '', 'refactor'), held(one, '', 'app').held], [{ held: 'stopped', by: 'you', why: '' }, 'running'])
  assert.deepEqual(held(none, '2026-10-27T10:00:00 now\n', 'errors'), { held: 'stopped', by: 'you', why: '' })
  const restart = of({ stopped: { tools: { at: 't', why: 'a restart on new code' } } })
  assert.deepEqual(held(restart, '', 'tools'), { held: 'stopped', by: 'rule', why: 'a restart on new code' })
})

test('a wait gives waiting by a rule with its words: the gate, the health check, bugs first, the Mac, the login, switched off', () => {
  for (const why of ['paused by the usage gate; looking again in 30 min', 'paused: GitHub is not answering', 'waits: 3 bugs queued',
    'a ticket session waits for the Mac', 'the login fails', OFF_WHY]) {
    assert.deepEqual(held(of({ waiting: { tests: why } }), '', 'tests'), { held: 'waiting', by: 'rule', why })
  }
})

test('a stop comes before a pause, a pause before a wait', () => {
  const all = of({ paused: { bugs: '' }, stopped: { bugs: { at: '', why: '' } }, waiting: { bugs: 'x' } })
  assert.equal(held(all, '', 'bugs').held, 'stopped')
  assert.equal(held({ ...all, stopped: {} }, '', 'bugs').held, 'paused')
})

test('holds.json is read by its shape; what is no shape is left out', () => {
  assert.deepEqual(parseHolds('{"paused":{"all":"t","x":3},"stopped":{"app":{"at":"a","why":"w"}},"waiting":[1]}'),
    { paused: { all: 't' }, stopped: { app: { at: 'a', why: 'w' } }, waiting: {} })
  assert.deepEqual(parseHolds('not json'), none)
  assert.deepEqual(parseHolds(null), none)
})

test('the files of before still read: alone, and under holds.json (which says the last word)', () => {
  const old = { PAUSED: '2026-10-27T09:00:00\n', 'PAUSED-bugs': '2026-10-27T09:30:00\n', STOP: '', 'STOP-tools': '',
    '.off-pr-watch-errors': '', '.off-pr-watch-watchdog': '', '.lane-ids': 'x' }
  const h = holdsFrom(old)
  assert.deepEqual(h.paused, { all: '2026-10-27T09:00:00', bugs: '2026-10-27T09:30:00' })
  assert.deepEqual(Object.keys(h.stopped).sort(), ['app', 'tools'])
  assert.deepEqual(h.waiting, { errors: OFF_WHY, watchdog: OFF_WHY })
  const both = holdsFrom({ ...old, [HOLDS]: JSON.stringify({ paused: { bugs: 'newer' } }) })
  assert.equal(both.paused.bugs, 'newer')
})

test('before the ids are taken the files carry the old names: PAUSED-testfix is the tests runner, PAUSED-tests the job', () => {
  const h = holdsFrom({ 'PAUSED-testfix': '', 'PAUSED-tests': '' })
  assert.deepEqual(Object.keys(h.paused).sort(), ['suite', 'tests'])
})

test('holdsRead asks for every hold file and the Stop\'s text', () => {
  const asked = []
  const { holds, stopped } = holdsRead((name) => { asked.push(name); return name === 'STOPPED' ? 'x now' : name === HOLDS ? '{"paused":{"all":"t"}}' : null })
  assert.deepEqual([holds.paused, stopped], [{ all: 't' }, 'x now'])
  assert.ok(asked.includes('holds.json') && asked.includes('PAUSED-bugs') && asked.includes('.off-pr-watch-watchdog'))
})
