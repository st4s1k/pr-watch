// The flow watch (runner/ts/flow.ts, flowlook.ts) on made-up samples of PR Watch's move log: three signals, from the
// log and the tables only (a move with no row, a key past its state's time limit, an expected next step that did not
// come; the fourth, truth, is in flowtruth.test.mjs), one line each to pr-watch-dev once, a signal closed when its key moves on, no states command: only the
// first signal and the day's first line says why, a look at most every 10 min, the Mac's sleep no time in a state.
// Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/flow.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { hm } from '../../../devboard/hooks/reader/clock.ts'
import { DEV, movesIn, NO_TABLES, signalsOf, tablesOf } from '../flow.ts'
import { flowLook } from '../flowlook.ts'
import { watch } from '../watchdog.ts'
import { watchWorld } from './watchkit.mjs'
import {
  at, CONFLICT, flowWorld, line, MERGED_NO_FINISH, NOW, PASS_WAITS, QUIET, RECHECK, RESETTLE, SECOND_PR, STEP_FIRST, TABLES, TICKET_TABLES, TWO_PRS,
} from './flowkit.mjs'

const lines = (sample, tables = TABLES) =>
  signalsOf(movesIn(sample), tablesOf(tables).tables, new Date(NOW * 1000), []).map((s) => s.line)
const hmAgo = (minutes) => hm(new Date((NOW - minutes * 60) * 1000))

test('each sample gives its signal', () => {
  assert.deepEqual(lines(MERGED_NO_FINISH), [
    'Flow: ABC-101 none → done by jira: shop#108 merged (step)',
    `Flow: ABC-101 pr Merged ${hmAgo(12)}, no step finishing after 10 min`,
    `Flow: shop#108 pr Merged ${hmAgo(12)}, no pr rebased after 3 min`,
  ])
  assert.deepEqual(lines(PASS_WAITS), ['Flow: shop#262:failing-check waits 30 min (limit 5)'])
  assert.deepEqual(lines(CONFLICT), [
    'Flow: shop#110 Conflicts with main 5 min (limit 3), owner you',
    `Flow: shop#109 pr Merged ${hmAgo(5)}, no pr rebased after 3 min`,
  ])
  assert.deepEqual(lines(RECHECK), ['Flow: shop#110@abc123 ended → running by watchdog (review)'])
  assert.deepEqual(lines(RESETTLE), ['Flow: shop#111/f2 settled → asked by session (finding)'])
})

const missed = (sample) =>
  signalsOf(movesIn(sample), tablesOf(TICKET_TABLES).tables, new Date(NOW * 1000), []).filter((s) => s.kind === 'missed')

test('a step logged just before the merge line counts', () => {
  assert.deepEqual(missed(STEP_FIRST).map((s) => s.line), [])
})

test('a jira move to any of the expected states counts', () => {
  const merge = STEP_FIRST.filter((l) => !l.includes('step ABC-105'))   // only the jira move to "story" before the merge
  assert.deepEqual(missed(merge).map((s) => s.line), [`Flow: shop#120 pr Merged ${hmAgo(12)}, no step Finishing after 10 min`])
})

test('a merge that waits for the ticket\'s other PR expects nothing; the last one does', () => {
  assert.deepEqual(missed(TWO_PRS).map((s) => s.line), [
    `Flow: shop#118 pr Merged ${hmAgo(12)}, no step Finishing after 10 min`,
    `Flow: shop#118 pr Merged ${hmAgo(12)}, no jira Merge after 10 min`,
  ])
})

test('a second PR merge expects no step or Jira move the first one already made', () => {
  assert.deepEqual(missed(SECOND_PR).map((s) => s.line), [])
  const only = SECOND_PR.filter((l) => l.includes('shop#131'))   // the only PR, no step move: it still alarms
  assert.equal(missed(only).length, 2)
})

test('a quiet flow gives none', () => {
  assert.deepEqual(lines(QUIET), [])
})

test('a line it cannot read is skipped', () => {
  const junk = ['', 'not a log line', line(9, 'shop#110 in conflicts'), line(8, 'pr shop#110: open → conflicts')]
  assert.deepEqual(lines([...junk, ...RESETTLE]), lines(RESETTLE))
  assert.deepEqual(lines(QUIET.concat(junk)), [])
  assert.equal(tablesOf('usage: pr-watch-ctl.sh <command>'), null)
  assert.equal(tablesOf('{"log": "/x"}'), null)
})

test('a signal is said once', () => {
  const w = flowWorld({ lines: PASS_WAITS })
  flowLook(w)
  assert.deepEqual(w.told, [{ name: DEV, text: 'Flow: shop#262:failing-check waits 30 min (limit 5)' }])
  w.later(10)
  flowLook(w)
  assert.equal(w.told.length, 1)
  assert.deepEqual(w.saved().signals.map((s) => [s.key, s.kind, s.state, s.said]), [['shop#262:failing-check', 'late', 'waits', true]])
  assert.equal(w.saved().signals[0].line, 'Flow: shop#262:failing-check waits 40 min (limit 5)')
})

test('a quiet look tells nothing', () => {
  const w = flowWorld({ lines: QUIET })
  flowLook(w)
  assert.deepEqual(w.told, [])
  assert.deepEqual(w.saved().signals, [])
})

test('several new signals go in one message, one line each', () => {
  const w = flowWorld({ lines: CONFLICT })
  flowLook(w)
  assert.equal(w.told.length, 1)
  assert.equal(w.told[0].text.split('\n').length, 2)
})

test('an unreachable session leaves it unsaid', () => {
  const w = flowWorld({ lines: RECHECK, tells: [{ status: 'unreached', why: 'no live session named pr-watch-dev' }] })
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
  const w = flowWorld({ lines: RECHECK, tells: [{ status: 'failed', why: 'exit 1' }] })
  flowLook(w)
  assert.deepEqual(w.saved().signals.map((s) => s.said), [false])
  assert.deepEqual(w.said, ['watchdog: flow: pr-watch-dev not reached (exit 1)'])
})

test('a key that moves on closes its signal', () => {
  const w = flowWorld({ lines: CONFLICT })
  flowLook(w)
  assert.deepEqual(w.saved().signals.map((s) => s.kind), ['late', 'missed'])
  w.later(10)
  w.add(line(9, 'pr shop#110: conflicts → rebased by pr-watch v3 · shop#109 merged', w.clock),
    line(8, 'step shop#109: none → finishing by jira v1', w.clock))
  flowLook(w)
  assert.deepEqual(w.saved().signals, [])
  assert.equal(w.told.length, 1)
})

test('no states command: refusals only, and the day\'s first message says why', () => {
  const w = flowWorld({ lines: MERGED_NO_FINISH.concat(CONFLICT), tables: null })
  flowLook(w)
  assert.deepEqual(w.told.map((t) => t.text.split('\n')), [[NO_TABLES, 'Flow: ABC-101 none → done by jira: shop#108 merged (step)']])
  w.later(10)
  w.add(line(1, 'would refuse finding shop#111/f2: settled → asked by session v3', w.clock))
  flowLook(w)
  assert.deepEqual(w.told[1].text.split('\n'), ['Flow: shop#111/f2 settled → asked by session (finding)'])
  w.later(25 * 60)
  w.add(line(1, 'would refuse review shop#110@abc123: ended → running by watchdog v5', w.clock))
  flowLook(w)
  assert.deepEqual(w.told[2].text.split('\n')[0], NO_TABLES)
})

test('no states command: the log is in the app\'s state folder', () => {
  const w = flowWorld({ tables: null })
  const paths = []
  w.appLog = (path) => {
    paths.push(path)
    return ''
  }
  flowLook(w)
  assert.deepEqual(paths, ['/app/state-machine.log'])
})

test('the tables name the log', () => {
  const w = flowWorld()
  const paths = []
  w.appLog = (path) => {
    paths.push(path)
    return ''
  }
  flowLook(w)
  assert.deepEqual(paths, ['/state/state-machine.log'])
})

test('at most once per 10 min', () => {
  const w = flowWorld({ lines: [] })
  flowLook(w)
  assert.equal(w.reads, 1)
  w.later(5)
  w.add(...RECHECK)
  flowLook(w)
  assert.equal(w.reads, 1)
  assert.deepEqual(w.told, [])
  w.later(5)
  flowLook(w)
  assert.equal(w.reads, 2)
  assert.equal(w.told.length, 1)
})

test('the Mac\'s sleep is no time in a state', () => {
  const w = flowWorld({ lines: PASS_WAITS })
  w.files.set('.mac-sleep', `${NOW - 1800} 0\n${NOW} ${28 * 60}\n`)
  flowLook(w)
  assert.deepEqual(w.told, [])
  assert.deepEqual(w.saved().signals, [])
})

test('the watchdog looks at the flow in its loop, and tells what it finds', async () => {
  const w = watchWorld({ stopAt: 2 })
  w.appLog = () => RECHECK.join('\n')
  await watch(w)
  assert.deepEqual(w.told, [{ name: DEV, text: `${NO_TABLES}\nFlow: shop#110@abc123 ended → running by watchdog (review)` }])
})

test('tables with a field of the wrong kind are read as far as they go', () => {
  const bad = JSON.stringify({ tables: [null, { name: 'pr', limits: null, owners: 7, labels: { a: 1 }, expects: { merged: 'x' } },
    { name: 'step', limits: { finishing: 'x', done: 3 }, expects: { merged: [['pr', 'rebased', 3], ['pr'], 'x'] } }] })
  const got = tablesOf(bad).tables
  assert.deepEqual(got.map((t) => t.name), ['pr', 'step'])
  assert.deepEqual(got[0], { name: 'pr', owners: {}, labels: {}, limits: {}, expects: {}, truth: {} })
  assert.deepEqual([got[1].limits, got[1].expects], [{ done: 3 }, { merged: [['pr', 'rebased', 3]] }])
  assert.deepEqual(lines(CONFLICT, bad), [])
})

test('the watchdog survives a look that throws, and says so', async () => {
  const w = watchWorld({ stopAt: 2 })
  w.states = () => {
    throw new Error('boom')
  }
  assert.equal(await watch(w), 0)
  assert.deepEqual(w.said, ['watchdog: cut or flow look failed (boom)'])
})

test('a states command that fails once keeps the open signals said: they are not told again', () => {
  const w = flowWorld({ lines: PASS_WAITS })
  flowLook(w)
  assert.equal(w.told.length, 1)
  w.later(10)
  w.tablesText = null
  flowLook(w)
  assert.deepEqual(w.saved().signals.map((s) => [s.kind, s.said]), [['late', true]])
  w.later(10)
  w.tablesText = TABLES
  flowLook(w)
  assert.equal(w.told.length, 1)
})

test('no states command and the first send fails: the next look says why again', () => {
  const w = flowWorld({ lines: RECHECK, tables: null, tells: [{ status: 'unreached', why: 'gone' }] })
  flowLook(w)
  w.later(10)
  flowLook(w)
  assert.deepEqual(w.told.map((t) => t.text.split('\n')[0]), [NO_TABLES, NO_TABLES])
  w.later(10)
  w.add(line(1, 'would refuse finding shop#111/f2: settled → asked by session v3', w.clock))
  flowLook(w)
  assert.equal(w.told[2].text.split('\n')[0], 'Flow: shop#111/f2 settled → asked by session (finding)')
})

test('a refused move is no state its key is in; an old state is no signal; a key that moves on closes the missed one', () => {
  assert.deepEqual(lines([line(20, 'refused pr shop#110: open → conflicts by github v2')]),
    ['Flow: shop#110 open → conflicts by github (pr)'])
  assert.deepEqual(lines([`${at(30 * 24 * 60)} pr shop#50: open → conflicts by github v1`]), [])
  assert.deepEqual(lines([line(20, 'pr shop#109: open → merged by github v3'), line(10, 'step shop#109: none → finishing by jira v1'),
    line(9, 'pr shop#109: merged → closed by github v4')]), [])
})

const REPO = fileURLToPath(new URL('../../../../', import.meta.url))
const APP_TABLES = spawnSync('python3', ['-I', '-c', [
  'import json, sys',
  `sys.path.insert(0, ${JSON.stringify(`${REPO}bin`)})`,
  'import statesctl',
  'from core import statemachine',
  'print(json.dumps({"log": "", "tables": [statemachine.as_json(t) for t in statesctl.tables()]}))',
].join('\n')], { encoding: 'utf8' }).stdout

test('the app\'s own tables: a PR past its new limit gives the late line', () => {
  assert.deepEqual(lines([line(70, 'pr shop#130: Fixing → Pushing by app v3')], APP_TABLES),
    ['Flow: shop#130 Pushing 1 h 10 min (limit 55), owner app · one commit'])
  assert.deepEqual(lines([line(40, 'pr shop#130: Fixing → Pushing by app v3')], APP_TABLES), [])
})
