// The tests runner's lane (hooks/lanes-tests.ts; the maintainer, 2026-10-21: "I basically want to take the tests from the
// bug runner queue and put them in a separate runner to run in parallel", the mockup agreed): "Tests in flight" over its
// queue "Tests", both drawn from d.testfix as the bug runner's are from d.bugs; its state in words, "waiting: load 31"
// while the load holds it, its own Pause, Session and Watch, a row of its own in NOW, and every line fitting from 60 to
// 140 columns.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { SHIPPING, TEST_ITEMS, TESTS_BUILDING, TESTS_IDLE, TESTS_LOAD, TESTS_STOPPED } from './fixtures.ts'
import { testEdge } from '../hooks/working.ts'
import { blocks, board, edgeOf, find, fits, keyOf, labels, must, said, texts } from './kit.tsx'

const WITH = (testfix: BoardData['testfix']): BoardData => ({ ...SHIPPING, testfix })

test('Tests in flight over Tests: its own two cards, after the Bugs', () => {
  const b = board(WITH(TESTS_IDLE), 140)
  expect(blocks(must(b, 'main')).map(keyOf)).toEqual(['flight', 'queue', 'bug-flight', 'bugs', 'test-flight', 'testfix'])
  expect(said(must(b, 'test-flight-h')).trim()).toBe('▾ TESTS IN FLIGHT')
  expect(said(must(b, 'testfix-h')).trim()).toMatch(/^▾ TESTS/)
})

test('nothing queued: its words, and the queue says no failing tests wait', () => {
  const b = board(WITH(TESTS_IDLE), 140)
  expect(said(must(b, 'tsf-wait'))).toBe('No test queued. It looks at main every 5 min.')
  expect(texts(must(b, 'testfix')).join('|')).toContain('No failing tests queued.')
})

test('its queue lists the tests job items from d.testfix, the one it builds first counted as building', () => {
  const b = board(WITH(TESTS_BUILDING), 140)
  const queue = texts(must(b, 'testfix')).join('|')
  expect(queue).toContain('1 building · 2 waiting')
  for (const i of TEST_ITEMS.slice(1)) expect(queue).toContain(i.title.replace(/\.$/, ''))
  expect(said(must(b, 'tsf-word'))).toBe('building')
  expect(labels(b, 'test-flight-h')).toEqual(['Pause', 'Watch'])
})

test('held by the load: "waiting: load 31 · starts under 20", the limit from the settings when set', () => {
  const b = board(WITH(TESTS_LOAD), 140)
  expect(said(must(b, 'tsf-load'))).toBe('Waiting: load 31 · starts under 20')
  const set = { ...SHIPPING.settings, testfix: { plan: { model: 'opus', effort: 'by-size' }, build: { model: 'sonnet', effort: 'by-size' },
    workflows: false, cloud: false, load: 25 } }
  expect(said(must(board({ ...WITH(TESTS_LOAD), settings: set }, 140), 'tsf-load'))).toBe('Waiting: load 31 · starts under 25')
  expect(find(board(WITH(TESTS_BUILDING), 140), 'tsf-load')).toBeUndefined()           // building: no wait to say
})

test('stopped: red edge, why and how to start it again; not running with tests queued: amber', () => {
  const stopped = board(WITH(TESTS_STOPPED), 140)
  expect(edgeOf(must(stopped, 'test-flight'))).toBe('error')
  expect(said(must(stopped, 'tsf-why'))).toMatch(/the build session did not finish/)
  const off = { ...TESTS_LOAD, runner: { ...TESTS_LOAD.runner, running: false, state: 'off', last: '' } }
  expect(edgeOf(must(board(WITH(off), 140), 'test-flight'))).toBe('warning')
})

test('not read yet: no buttons, as the other lanes', () => {
  expect(texts(must(board(WITH(null), 95), 'test-flight')).join('|')).toBe('▾ |TESTS IN FLIGHT|Not read yet.')
})

test('every state draws and fits from 60 to 140 columns', () => {
  for (const state of [TESTS_IDLE, TESTS_LOAD, TESTS_BUILDING, TESTS_STOPPED, null]) {
    for (const cols of [60, 80, 95, 140]) fits(board(WITH(state), cols), cols)
  }
})

test('NOW has a row for it: its name, its state, its Pause; none while the board has not read it', () => {
  const b = board(WITH(TESTS_IDLE), 140)
  expect(said(must(b, 'now-testfix'))).toMatch(/^● tests runner {2}waiting for a test/)
  expect(labels(b, 'now-testfix')).toContain('Pause')
  expect(find(board(WITH(null), 140), 'now-testfix')).toBeUndefined()
  expect(said(must(board({ ...WITH(TESTS_IDLE), lane_pauses: { testfix: '21:04' } }, 140), 'now-testfix'))).toMatch(/paused by you/)
})

test('its edge: pulses while it has a session or a stage running, calm waiting, grey restarting, none read: calm', () => {
  expect(testEdge(WITH(null))).toBe('dim')
  expect(testEdge(WITH(TESTS_IDLE))).toBe('dim')
  expect(testEdge({ ...WITH(TESTS_IDLE), sessions: { runner: [{ label: 'build', pid: '7', minutes: 3, lane: 'testfix' }], other: [] } })).toBe('pulse')
  expect(testEdge({ ...WITH(TESTS_IDLE), sessions: { runner: [{ label: 'build', pid: '7', minutes: 3, lane: 'bugs' }], other: [] } })).toBe('dim')
  expect(testEdge(WITH({ ...TESTS_IDLE, runner: { ...TESTS_IDLE.runner, state: 'restarting' } }))).toBe('inactive')
})
