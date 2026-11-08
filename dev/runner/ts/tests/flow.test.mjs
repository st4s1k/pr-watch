// The flow watch (runner/ts/flow.ts, flowlook.ts) on made-up samples of PR Watch's moves and tables as prw prints them:
// two signals (a refused move, a key past its state's time limit), one line each to pr-watch-dev once, a signal closed
// when its key moves on, a failed prw read said once with its reason, a look at most every 10 min, the Mac's sleep no
// time in a state.
// Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/flow.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { DEV, movesOf, signalsOf, tablesOf } from '../flow.ts'
import { flowLook } from '../flowlook.ts'
import { watch } from '../watchdog.ts'
import { watchWorld } from './watchkit.mjs'
import { CONFLICT, flowWorld, MERGED_NO_FINISH, move, MOVES, NOW, PASS_WAITS, QUIET, REFUSED, REFUSED_2, TABLES } from './flowkit.mjs'

const lines = (sample, tables = TABLES) =>
  signalsOf(movesOf(MOVES(sample).json), tablesOf(tables.json), new Date(NOW * 1000), []).map((s) => s.line)

test('each sample gives its signal', () => {
  assert.deepEqual(lines(MERGED_NO_FINISH), ['Flow: ABC-101 none → done by jira: shop#108 merged (step)'])
  assert.deepEqual(lines(PASS_WAITS), ['Flow: shop#262:failing-check Waits 30 min (limit 5), owner app'])
  assert.deepEqual(lines(CONFLICT), ['Flow: shop#110 Conflicts with main 5 min (limit 3), owner you'])
  assert.deepEqual(lines(REFUSED), ['Flow: shop#110@abc123 ended → running by watchdog (review)'])
  assert.deepEqual(lines(REFUSED_2), ['Flow: shop#111/f2 settled → asked by session (finding)'])
})

test('a PR In review with its pass coming is not late', () => {
  const review = move(18, 'pr', 'shop#120', 'open', 'in_review')
  const late = ['Flow: shop#120 In review 18 min (limit 10), owner session']
  assert.deepEqual(lines([review, move(17, 'pass', 'shop#120', 'none', 'queued')]), [])
  assert.deepEqual(lines([review, move(15, 'pass', 'shop#120', 'queued', 'running')]), [])
  assert.deepEqual(lines([review, move(15, 'pass', 'shop#120', 'running', 'paused')]), [])
  assert.deepEqual(lines([review]), late)
  assert.deepEqual(lines([review, move(16, 'pass', 'shop#120', 'queued', 'ended')]), late)
  assert.deepEqual(lines([move(17, 'pass', 'shop#120', 'none', 'queued')]), [], 'a queued pass has no limit')
})

test('while checks are Manual a PR state is never late; other tables still are', () => {
  const at = (sample, manual) => signalsOf(movesOf(MOVES(sample).json), tablesOf(TABLES.json), new Date(NOW * 1000), [], manual).map((s) => s.line)
  assert.deepEqual(at(CONFLICT, true), [])
  assert.deepEqual(at(CONFLICT, false), ['Flow: shop#110 Conflicts with main 5 min (limit 3), owner you'])
  assert.deepEqual(at(PASS_WAITS, true), ['Flow: shop#262:failing-check Waits 30 min (limit 5), owner app'])
  assert.deepEqual(at(REFUSED, true), ['Flow: shop#110@abc123 ended → running by watchdog (review)'])
})

test('Manual raises nothing for a PR state; when it ends the whole time in the state counts', () => {
  const w = flowWorld({ moves: CONFLICT })
  w.manual = true
  flowLook(w)
  assert.deepEqual(w.told, [])
  assert.deepEqual(w.saved().signals, [])
  w.later(10)
  w.manual = false
  flowLook(w)
  assert.deepEqual(w.told, [{ name: DEV, text: 'Flow: shop#110 Conflicts with main 15 min (limit 3), owner you' }])
})

test('a quiet flow gives none', () => {
  assert.deepEqual(lines(QUIET), [])
})

test('what prw printed that is no list gives null; a field of the wrong kind is left out', () => {
  assert.equal(tablesOf({ version: 1 }), null)
  assert.equal(movesOf({ version: 1, moves: 'x' }), null)
  assert.deepEqual(movesOf({ moves: [null, { at: 'x' }, ...MOVES(REFUSED).json.moves] }).map((m) => m.key), ['shop#110@abc123'])
  const bad = { tables: [null, { name: 'pr', states: [null, { id: 'a', word: 1, owner: 2, limit: 'x' }, { id: 'b', limit: 3 }] }, { name: 'step' }] }
  assert.deepEqual(tablesOf(bad), [{ name: 'pr', labels: {}, owners: {}, limits: { b: 3 } }, { name: 'step', labels: {}, owners: {}, limits: {} }])
  assert.deepEqual(lines(CONFLICT, { json: bad }), [])
})

test('a refused move is no state its key is in; an old one is no signal', () => {
  assert.deepEqual(lines([move(20, 'pr', 'shop#110', 'open', 'conflicts', { refused: true })]),
    ['Flow: shop#110 open → conflicts by app (pr)'])
  assert.deepEqual(lines([move(30 * 24 * 60, 'pr', 'shop#50', 'open', 'conflicts')]), [])
  assert.deepEqual(lines([...REFUSED, move(5, 'review', 'shop#110@abc123', 'ended', 'running')]), [])
})

test('a signal is said once', () => {
  const w = flowWorld({ moves: PASS_WAITS })
  flowLook(w)
  assert.deepEqual(w.told, [{ name: DEV, text: 'Flow: shop#262:failing-check Waits 30 min (limit 5), owner app' }])
  w.later(10)
  flowLook(w)
  assert.equal(w.told.length, 1)
  assert.deepEqual(w.saved().signals.map((s) => [s.key, s.kind, s.state, s.said]), [['shop#262:failing-check', 'late', 'waits', true]])
  assert.equal(w.saved().signals[0].line, 'Flow: shop#262:failing-check Waits 40 min (limit 5), owner app')
})

test('a quiet look tells nothing', () => {
  const w = flowWorld({ moves: QUIET })
  flowLook(w)
  assert.deepEqual(w.told, [])
  assert.deepEqual(w.saved().signals, [])
})

test('moves are asked from yesterday\'s UTC day', () => {
  const w = flowWorld()
  flowLook(w)
  assert.deepEqual(w.sinces, [new Date((NOW - 24 * 3600) * 1000).toISOString().slice(0, 10)])
})

test('an unreachable session leaves it unsaid', () => {
  const w = flowWorld({ moves: REFUSED, tells: [{ status: 'unreached', why: 'no live session named pr-watch-dev' }] })
  flowLook(w)
  assert.deepEqual(w.saved().signals.map((s) => s.said), [false])
  assert.deepEqual(w.said, ['watchdog: flow: pr-watch-dev not reached (no live session named pr-watch-dev)'])
  w.later(10)
  flowLook(w)
  assert.equal(w.told.length, 2)
  assert.equal(w.told[1].text, w.told[0].text)
  assert.deepEqual(w.saved().signals.map((s) => s.said), [true])
  assert.equal(w.said.length, 1)
})

test('a failed send leaves it unsaid too', () => {
  const w = flowWorld({ moves: REFUSED, tells: [{ status: 'failed', why: 'exit 1' }] })
  flowLook(w)
  assert.deepEqual(w.saved().signals.map((s) => s.said), [false])
  assert.deepEqual(w.said, ['watchdog: flow: pr-watch-dev not reached (exit 1)'])
})

test('a key that moves on closes its signal', () => {
  const w = flowWorld({ moves: CONFLICT })
  flowLook(w)
  assert.deepEqual(w.saved().signals.map((s) => s.kind), ['late'])
  w.later(10)
  w.add(move(9, 'pr', 'shop#110', 'conflicts', 'rebased', { by: 'pr-watch' }, w.clock))
  flowLook(w)
  assert.deepEqual(w.saved().signals, [])
  assert.equal(w.told.length, 1)
})

test('at most once per 10 min', () => {
  const w = flowWorld()
  flowLook(w)
  assert.equal(w.sinces.length, 1)
  w.later(5)
  w.add(...REFUSED)
  flowLook(w)
  assert.equal(w.sinces.length, 1)
  assert.deepEqual(w.told, [])
  w.later(5)
  flowLook(w)
  assert.equal(w.sinces.length, 2)
  assert.equal(w.told.length, 1)
})

test('the Mac\'s sleep is no time in a state', () => {
  const w = flowWorld({ moves: PASS_WAITS })
  w.files.set('.mac-sleep', `${NOW - 1800} 0\n${NOW} ${28 * 60}\n`)
  flowLook(w)
  assert.deepEqual(w.told, [])
  assert.deepEqual(w.saved().signals, [])
})

test('a failed prw read is said once with its reason; the open signals stay said; the next good read clears it', () => {
  const w = flowWorld({ moves: PASS_WAITS })
  flowLook(w)
  assert.equal(w.told.length, 1)
  w.later(10)
  w.tablesRead = { failed: 'prw tables failed (exit 2): boom' }
  flowLook(w)
  w.later(10)
  flowLook(w)
  assert.deepEqual(w.said, ['watchdog: flow: prw tables failed (exit 2): boom'])
  assert.deepEqual(w.saved().signals.map((s) => [s.kind, s.said]), [['late', true]])
  assert.equal(w.saved().failed, 'prw tables failed (exit 2): boom')
  w.later(10)
  w.tablesRead = TABLES
  w.movesRead = { failed: 'prw state moves printed no JSON' }
  flowLook(w)
  assert.deepEqual(w.said.at(-1), 'watchdog: flow: prw state moves printed no JSON')
  w.later(10)
  w.movesRead = MOVES(PASS_WAITS)
  flowLook(w)
  assert.equal(w.saved().failed, '')
  assert.equal(w.told.length, 1)
})

test('a read with no list is a failed read too', () => {
  const w = flowWorld({ tables: { json: { version: 1 } } })
  flowLook(w)
  assert.deepEqual(w.said, ['watchdog: flow: prw tables gave no tables list'])
})

test('the watchdog looks at the flow in its loop, and tells what it finds', async () => {
  const w = watchWorld({ stopAt: 2 })
  w.tables = () => TABLES
  w.moves = () => MOVES(REFUSED)
  await watch(w)
  assert.deepEqual(w.told, [{ name: DEV, text: 'Flow: shop#110@abc123 ended → running by watchdog (review)' }])
})

test('the watchdog survives a look that throws, and says so', async () => {
  const w = watchWorld({ stopAt: 2 })
  w.tables = () => {
    throw new Error('boom')
  }
  assert.equal(await watch(w), 0)
  assert.deepEqual(w.said, ['watchdog: cut or flow look failed (boom)'])
})
