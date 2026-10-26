// A runner's red errors (the stop of either runner, an inbox file not applied, a Stuck row) as error records for the
// errors loop (runner/ts/runnererrors.ts): what each source gives, and what is no error. The records' taking and
// triage: errorwatch.test.mjs, errorsloop.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { runnerErrors } from '../runnererrors.ts'

const NOW = new Date(2026, 9, 26, 12, 30)
const stop = (why, time = '09:15', item = 'An item.') => ({ running: false, stopped: { item, why, said: '', time } })
const stuck = (key, tone, what, since = '') => ({ key, tone, what, since, minutes: null })

test('each of the four runner errors is one record with its source and lane tools', () => {
  const d = {
    runner: stop('the build session did not finish'),
    bugs: { runner: stop('no result line', '10:00', 'A bug.') },
    not_applied: [{ time: '2026-10-26 11:05', lane: 'testfix', text: 'inbox not applied: fatal: unable to read tree' },
      { time: '2026-10-26 11:06', lane: 'bugs', text: 'not dropped: x.txt' }, { time: '2026-10-26 11:07', lane: '', text: 'not queued: y.item' }],
    stuck: [stuck('bugs-off', 'warning', '1 bug waits: the bug runner is not running', '08:00'), stuck('x', 'error', 'no time')],
  }
  const found = runnerErrors(d, NOW)
  assert.deepEqual(found.map((r) => [r.source, r.severity, r.message, r.failingSince]), [
    ['Runner', 'error', 'stopped: the build session did not finish', '2026-10-26T09:15:00'],
    ['Bug runner', 'error', 'stopped: no result line', '2026-10-26T10:00:00'],
    ['Tests runner', 'error', 'inbox not applied: fatal: unable to read tree', '2026-10-26T11:05:00'],
    ['Bug runner', 'error', 'not dropped: x.txt', '2026-10-26T11:06:00'],
    ['Runner', 'error', 'not queued: y.item', '2026-10-26T11:07:00'],
    ['Stuck', 'warning', '1 bug waits: the bug runner is not running', '2026-10-26T08:00:00'],
    ['Stuck', 'error', 'no time', null]])
  assert.equal(found[5].severity, 'warning')
  for (const r of found) {
    assert.match(r.id, /^runner-[0-9a-f]{12}$/)
    assert.deepEqual([r.lane, r.count, r.detail, r.link], ['tools', 1, null, null])
  }
  assert.equal(new Set(found.map((r) => r.id)).size, found.length)
  assert.deepEqual(runnerErrors(d, NOW), found)     // the same read gives the same ids
})

test('a stop with no reason, and a time later than now is yesterday', () => {
  const [r] = runnerErrors({ runner: stop('', '23:50') }, NOW)
  assert.equal(r.message, 'stopped: no reason given')
  assert.equal(r.failingSince, '2026-10-25T23:50:00')
})

test('a runner stopped by you or finished gives none', () => {
  const d = { runner: stop('stopped (STOP file)'), bugs: { runner: stop('the queue is empty') } }
  assert.deepEqual(runnerErrors(d, NOW), [])
  assert.deepEqual(runnerErrors({ runner: { running: true, stopped: { why: 'x', time: '09:00' } } }, NOW), [])
})

test('amber doctors and stuck stop/failed rows give none', () => {
  const d = { stuck: [stuck('stopped:09:15:x', 'error', 'a'), stuck('bugs-stopped:x', 'error', 'b'), stuck('failed:t', 'error', 'c'),
    stuck('doctors:tests:17:09', 'warning', 'd'), stuck('doctors:tests:17:10', 'error', 'doctors down')] }
  assert.deepEqual(runnerErrors(d, NOW).map((r) => [r.source, r.message, r.severity]), [['Stuck', 'doctors down', 'error']])
})
