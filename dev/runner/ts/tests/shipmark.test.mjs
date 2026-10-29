// An item leaves the queue when it ships (runner/ts/shipmark.ts): by the title its build recorded, also after a doctor's
// push or a restart; a failed mark is said and tried again at the next ship. Run: node --test runner/ts/tests/shipmark.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { exactNames } from '../queuedir.ts'
import { markPushed, markPushedIn } from '../shipmark.ts'
import { ship } from '../ship.ts'
import { shipKit } from './shipkit.mjs'

const BUILT = 'built00aaa'
const SUBJECT = 'First item. What it does.'   // the kit's commit subject
const world = () => {
  const w = shipKit()
  w.files[BUILT] = { 'bin/a.py': 'x = 1\n' }
  w.done = []
  w.failDone = ''
  w.queueDone = (title, sha) => {
    w.done.push([title, sha])
    return w.failDone
  }
  return w
}

test("a doctor's push marks the item its build recorded, though the commit subject differs", async () => {
  const w = world()
  w.flightRecord = { titles: ['Second item.'], sha: BUILT, subject: SUBJECT, pushed: false }
  markPushed(w, BUILT)
  assert.deepEqual(w.done, [['Second item.', BUILT]])
  assert.equal(w.flightRecord, null)
})

test('a push with no record marks the item by the commit subject', () => {
  const w = world()
  markPushed(w, BUILT)
  assert.deepEqual(w.done, [['First item. What it does.', BUILT]])
})

test('a restart that ships a commit with no title takes the recorded one, not the subject', async () => {
  const w = world()
  w.flightRecord = { titles: ['Same start, the second.'], sha: BUILT, subject: SUBJECT, pushed: false }
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.done, [['Same start, the second.', BUILT]])
})

test('a record of another commit is not taken for this one', async () => {
  const w = world()
  w.flightRecord = { titles: ['Parked long ago.'], sha: 'other', subject: 'Parked long ago.', pushed: false }
  await ship(w, BUILT)
  assert.deepEqual(w.done, [['First item. What it does.', BUILT]])
})

test('a mark that fails is said in queue.log and tried again at the next ship', async () => {
  const w = world()
  w.failDone = 'the queue branch did not push'
  assert.equal(await ship(w, BUILT, 'First item.'), 'shipped')
  assert.ok(w.said.includes('  could not mark First item. done: the queue branch did not push'))
  assert.deepEqual(w.flightRecord, { titles: ['First item.'], sha: BUILT, subject: SUBJECT, pushed: true })
  w.failDone = ''
  w.files.next00bbb = { 'bin/b.py': 'y = 1\n' }
  await ship(w, 'next00bbb', 'Next item.')
  assert.deepEqual(w.done.map((d) => d[0]), ['First item.', 'First item.', 'Next item.'])
  assert.equal(w.flightRecord, null)
})

test('a parked item leaves no record', async () => {
  const w = world()
  w.files.fixed00 = { 'bin/x/api.py': 'x = 1\n' }
  w.files[BUILT] = { 'bin/x/api.py': 'x = 1\n' }
  w.tests = { [BUILT]: ['x.tests.test_api'], fixed00: ['x.tests.test_api'] }
  w.failingTests = ['x.tests.test_api']
  w.sessions = [{ result: 'READY fixed00 fix' }]
  assert.equal(await ship(w, BUILT, 'First item.'), 'parked')
  assert.equal(w.flightRecord, null)
})

test('a restart with a rebased commit (another sha, the same subject) still takes the recorded title', async () => {
  const w = world()
  w.flightRecord = { titles: ['Part item, part 2.'], sha: 'old00', subject: SUBJECT, pushed: false }
  await ship(w, BUILT)
  assert.deepEqual(w.done, [['Part item, part 2.', BUILT]])
})

test("a doctor's push of another commit leaves the item in flight alone", () => {
  const w = world()
  w.subject = () => 'Doctor fix.'
  w.flightRecord = { titles: ['Next item.'], sha: BUILT, subject: SUBJECT, pushed: false }
  markPushed(w, 'doctor00')
  assert.deepEqual(w.done, [['Doctor fix.', 'doctor00']])
  assert.equal(w.flightRecord.titles[0], 'Next item.')
})

test('the record says pushed as soon as the push lands, before the release', async () => {
  const w = world()
  w.cut = () => {
    throw new Error('the runner died in the release')
  }
  await assert.rejects(ship(w, BUILT, 'First item.'))
  assert.equal(w.flightRecord.pushed, true)
  assert.equal(w.flightRecord.titles[0], 'First item.')
})

test('exactNames: the whole title only, its full stop or not; two files with it are two names', () => {
  const file = (name, title) => ({ name, text: `**${title}** *(S · bug)* Words.\n` })
  const files = [file('a', 'Fix the gate.'), file('b', 'Fix the gate twice.'), file('c', 'Fix the gate.')]
  assert.deepEqual(exactNames(files, 'Fix the gate.'), ['a', 'c'])
  assert.deepEqual(exactNames(files, 'Fix the gate'), ['a', 'c'])
  assert.deepEqual(exactNames(files, 'Fix the'), [])
  assert.deepEqual(exactNames(files, 'Fix the gate twice.'), ['b'])
})

test("a doctor's push marks a bug runner's item in the bugs queue, not the feature one", () => {
  const app = world()
  const bugs = world()
  app.itemText = () => null                              // the feature queue has no such item
  bugs.itemText = (title) => (title === SUBJECT ? 'text' : null)
  markPushedIn([app, bugs], BUILT)
  assert.deepEqual(app.done, [])
  assert.deepEqual(bugs.done, [[SUBJECT, BUILT]])
})
