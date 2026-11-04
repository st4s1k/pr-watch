// run-queue.sh health (runner/ts/devhealth.ts) on made-up facts: a fine world is green; each rule gives its line for one
// mismatch and nothing when the facts agree; not green exits 1 and the JSON and the text agree. No live state, no tmux.
// Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/devhealth.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { gzipSync } from 'node:zlib'
import { hm, isoSeconds, plusMinutes, ymd, ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { holdsRead } from '../../../devboard/hooks/reader/holds.ts'
import { LANES } from '../../../devboard/hooks/reader/watchlanes.ts'
import { HEALTH, WATCHDOG } from '../control.ts'
import { pastLines } from '../logrotateworld.mjs'
import { answer, boardAgrees, healthGreen, lanesRun, leftForYou, logsClean, problems, watchdogLooks } from '../devhealth.ts'
import { boardOf } from '../healthworld.mjs'
import { caseWorld, program, withEnv } from './boardkit.mjs'

const NOW = new Date(2026, 9, 28, 14, 0)
const ago = (minutes) => plusMinutes(NOW, -minutes)
const at = (minutes, words) => `${ymdhm(ago(minutes))} ${words}`   // a queue.log line written <minutes> ago

// The facts of holds and restart marks, from the names the files had before holds.json (holds.ts reads them still)
const switches = (...names) => ({ ...holdsRead((n) => (names.includes(n) ? '' : null)),
  restarts: new Set(names.filter((n) => n.startsWith('.restart-')).map((n) => n.slice(9))) })

const lane = () => ({ queue: { count: 0 }, runner: { running: true }, building: null })
const BOARD = { queue: { count: 0 }, runner: { running: true }, building: null, bugs: lane(), testfix: lane(), rust: lane(),
  tools: { queue: { count: 0 }, runner: { running: true, item: '' } } }

// A world where everything is fine; <over> changes some of it
const world = (over = {}) => ({ now: NOW, watchdogLook: ago(1), up: new Set([WATCHDOG, HEALTH, ...LANES.map((l) => l.tmux)]), logsDay: ymd(NOW),
  ...switches(), lines: [], lastLook: ago(60), health: { green: true, at: isoSeconds(ago(1)), failing: [], red_since: null },
  builders: 2, folders: { app: 0, bugs: 0, rust: 0, tests: 0, tools: 0 }, board: structuredClone(BOARD), ...over })
const without = (f, ...names) => ({ ...f, up: new Set([...f.up].filter((n) => !names.includes(n))) })
const lines = (rule, f) => rule(f).map((p) => p.line)

test('a fine world is green', () => {
  assert.deepEqual(answer(world(), false), { text: 'dev: green', code: 0 })
  assert.deepEqual(answer(world(), true), { text: '{"green":true,"problems":[]}', code: 0 })
})

test('the log cleanup: a day old is fine, older or missing is red while the health loop runs', () => {
  assert.deepEqual(lines(logsClean, world({ logsDay: ymd(ago(24 * 60)) })), [])
  assert.deepEqual(lines(logsClean, world({ logsDay: ymd(ago(48 * 60)) })), ['log cleanup stopped: last ran 2026-10-26 · tools'])
  assert.deepEqual(lines(logsClean, world({ logsDay: '' })), ['log cleanup never ran: state/.logs-day is missing · tools'])
  assert.deepEqual(lines(logsClean, without(world({ logsDay: '' }), HEALTH)), [])   // no loop, no cleanup to wait for
  assert.deepEqual(lines(logsClean, world({ logsDay: '', ...switches('STOPPED') })), [])
})

test('the watchdog: its session gone, or no look in 10 min', () => {
  assert.deepEqual(lines(watchdogLooks, world({ watchdogLook: ago(11) })), [`watchdog: no look in 10 min since ${hm(ago(11))} · dev session`])
  assert.deepEqual(lines(watchdogLooks, world({ watchdogLook: ago(9) })), [])
  assert.deepEqual(lines(watchdogLooks, without(world(), WATCHDOG)), ['watchdog: its tmux session is gone · dev session'])
  assert.deepEqual(lines(watchdogLooks, world({ watchdogLook: null })), ['watchdog: no look in 10 min · dev session'])
  for (const off of ['STOPPED', '.off-pr-watch-watchdog']) {   // the maintainer's own stop: no problem
    assert.deepEqual(lines(watchdogLooks, without(world(switches(off)), WATCHDOG)), [])
  }
})

test('a lane that should run: gone with no stop of the maintainer is a problem, with one it is not', () => {
  const gone = without(world(), 'pr-watch-tools-runner')
  assert.deepEqual(lines(lanesRun, gone), ['the tools runner is not running · watchdog'])
  for (const file of ['STOP-tools', 'PAUSED-tools', 'PAUSED', '.off-pr-watch-tools-runner', '.restart-pr-watch-tools-runner', 'STOPPED']) {
    assert.deepEqual(lines(lanesRun, { ...gone, ...switches(file) }), [], file)
  }
  assert.deepEqual(lines(lanesRun, { ...gone, lines: [at(30, '[tools] the queue is empty')] }), [])
  assert.deepEqual(lines(lanesRun, { ...gone, lines: [at(30, '[tools] stopped (STOP file)')] }), [])
  const after = [at(40, '[tools] stopped (STOP file)'), at(30, '  groomed: 5 → 3'), at(20, 'queued: X (by hand)')]   // lines after the stop
  assert.deepEqual(lines(lanesRun, { ...gone, lines: after }), [])
  assert.equal(lines(lanesRun, { ...gone, lines: [...after, at(10, '[tools] start: Y.')] }).length, 1)   // started again, then gone
  const stopped = [at(30, '[tools] stopping: the loop failed in node (x)')]
  assert.deepEqual(lines(lanesRun, { ...gone, lines: stopped }), [`the tools runner is not running since ${hm(ago(30))} · watchdog`])
  assert.deepEqual(lines(lanesRun, without(world(switches('PAUSED')), 'pr-watch-errors')), ['the errors loop is not running · watchdog'])   // a pause never holds a loop
})

test('left for the maintainer, or a runner park, after the last look; nothing before it', () => {
  const left = at(20, 'watchdog: the runner Build stuck 1 h (usually 13 min): left for the maintainer (the 4th in 12 h)')
  const parked = at(10, 'queue folder: tools: Some item: queued → parked (plan wrong) by the runner')
  assert.deepEqual(lines(leftForYou, world({ lines: [left, parked] })), [
    `watchdog: the runner Build stuck 1 h (usually 13 min): left for the maintainer (the 4th in 12 h) since ${hm(ago(20))} · maintainer`,
    `queue folder: tools: Some item: queued → parked (plan wrong) by the runner since ${hm(ago(10))} · maintainer`])
  assert.deepEqual(lines(leftForYou, world({ lines: [left, parked], lastLook: ago(5) })), [])
  assert.deepEqual(lines(leftForYou, world({ lines: [left.replace('left for', 'fine for'), parked.replace('runner', 'hand')] })), [])
  assert.equal(leftForYou(world({ lines: [at(1, 'x '.repeat(100) + 'left for the maintainer')] }))[0].what.length, 120)
  assert.equal(leftForYou(world({ lines: [left], lastLook: null }))[0].since, hm(ago(20)))   // no look kept: the last 2 h
  assert.deepEqual(lines(leftForYou, world({ lines: [at(130, 'left for the maintainer')], lastLook: null })), [])
})

test('the board agrees with the folders, the tmux sessions and the log, lane by lane', () => {
  assert.deepEqual(lines(boardAgrees, world()), [])
  const tools = (over) => world({ board: { ...BOARD, tools: { ...BOARD.tools, ...over } } })
  assert.deepEqual(lines(boardAgrees, { ...tools({ queue: { count: 31 } }), folders: { app: 0, bugs: 0, rust: 0, tests: 0, tools: 32 } }),
    ['board: the tools runner shows 31 waiting, its folder holds 32 · tools'])
  assert.deepEqual(lines(boardAgrees, without(world(), 'pr-watch-tools-runner')),
    ['board: the tools runner shows running, its tmux session is not running · tools'])
  assert.deepEqual(lines(boardAgrees, tools({ runner: { running: false } })),
    ['board: the tools runner shows not running, its tmux session is running · tools'])
  const flying = world({ board: { ...BOARD, tools: { ...BOARD.tools, queue: { count: 31 }, flight: {} } },
    folders: { app: 0, bugs: 0, rust: 0, tests: 0, tools: 32 } })   // an item past its check: the folder still holds it
  assert.deepEqual(lines(boardAgrees, flying), [])
  assert.equal(lines(boardAgrees, { ...flying, board: { ...flying.board, tools: { ...flying.board.tools, flight: null } } }).length, 1)
  assert.deepEqual(lines(boardAgrees, { ...without(world(), 'pr-watch-tools-runner'), ...switches('.restart-pr-watch-tools-runner') }), [])
  const started = [at(50, '[tools] start: First one.'), at(40, '[tools] start: Second one.')]
  const building = (item, log) => ({ ...tools({ runner: { running: true, item } }), lines: log })
  assert.deepEqual(lines(boardAgrees, building('Second one', started)), [])
  assert.deepEqual(lines(boardAgrees, building('First one', started)),
    ['board: the tools runner shows building "First one", the log\'s last start is "Second one" · tools'])
  const bug = world({ board: { ...BOARD, bugs: { ...lane(), building: { item: 'A bug' } } }, lines: [at(5, '[bugs] start: A bug.')] })
  assert.deepEqual(lines(boardAgrees, bug), [])
  const feature = world({ board: { ...BOARD, building: { item: 'An item' } }, lines: [at(5, 'start: An item (while the item before is tested)')] })
  assert.deepEqual(lines(boardAgrees, feature), [])
  assert.deepEqual(lines(boardAgrees, world({ board: "can't read the log" })), ["the board's read failed: can't read the log · tools"])
})

test('the runners\' health check: unreadable, or red over 30 min', () => {
  const red = (minutes) => world({ health: { green: false, at: isoSeconds(ago(1)), failing: ['GitHub', "Claude's login"], red_since: isoSeconds(ago(minutes)) } })
  assert.deepEqual(lines(healthGreen, red(31)), [`runners' health check red since ${hm(ago(31))}: GitHub, Claude's login · maintainer`])
  assert.deepEqual(lines(healthGreen, red(29)), [])
  assert.deepEqual(lines(healthGreen, { ...red(31), ...switches('STOPPED') }), [])   // the loop ended with the rest
  assert.deepEqual(lines(healthGreen, world({ health: {} })), ["runners' health check: health.json unreadable · watchdog"])
})

test('not green exits 1 and the JSON and the text agree', () => {
  const f = without(world({ watchdogLook: ago(11) }), 'pr-watch-tools-runner')
  assert.equal(problems(f).length, 3)   // the watchdog, the tools runner gone, and the board showing it running
  const text = answer(f, false)
  const json = answer(f, true)
  assert.equal(text.code, 1)
  assert.equal(json.code, 1)
  const out = JSON.parse(json.text)
  assert.equal(out.green, false)
  assert.deepEqual(out.problems.map((p) => p.line), text.text.split('\n'))
  assert.deepEqual(Object.keys(out.problems[0]).sort(), ['line', 'owner', 'rule', 'since', 'what'])
})

test('a quiet clock across midnight: yesterday 23:50 in the archive and today 00:10 give the same lanes as one file', () => {
  const dir = mkdtempSync(join(tmpdir(), 'devhealth-'))
  try {
    mkdirSync(join(dir, 'archive'))
    const before = `${ymdhm(plusMinutes(NOW, -15 * 60))} [tools] stopping: the loop failed in node (x)\n`   // 23:00 the day before
    const after = `${ymdhm(plusMinutes(NOW, -13 * 60))} watchdog: started the tools runner\n`
    const day = ymd(plusMinutes(NOW, -24 * 60))
    writeFileSync(join(dir, 'archive', `queue-${day}.log.gz`), gzipSync(before))
    writeFileSync(join(dir, 'queue.log'), after)
    const split = pastLines(join(dir, 'queue.log'), NOW)
    const whole = (before + after).split('\n').filter(Boolean)
    const gone = without(world(), 'pr-watch-tools-runner')
    assert.deepEqual(split, whole)
    assert.deepEqual(lines(lanesRun, { ...gone, lines: split }), lines(lanesRun, { ...gone, lines: whole }))
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('a wait left by a runner that died is no stop of yours: only "switched off" is', () => {
  const gone = without(world(), 'pr-watch-bugs')
  const waits = (why) => ({ ...gone, holds: { paused: {}, stopped: {}, waiting: { bugs: why } } })
  assert.deepEqual(lines(lanesRun, waits('paused by the usage gate; looking again in 30 min')), ['the bug runner is not running · watchdog'])
  assert.deepEqual(lines(lanesRun, waits('switched off: start turns it on')), [])
})

// The board's read by the real program (prw-dev progress, run-queue.sh health reads it so): on the saved state folder of
// a normal day (board-window/tests/progress/day) it gives each lane its count, whether it runs and the item it builds
test("the board's read gives each lane its count, whether it runs and its item (the day case)", () => {
  program()
  const w = caseWorld('day')
  try {
    const d = withEnv(w.env, () => boardOf({ t: w.t }))
    const lane = (b) => [b.queue.count, b.runner.running, b.building?.item ?? null]
    assert.deepEqual(lane(d), [3, true, 'Logs: every tab newest on top'])
    assert.deepEqual(lane(d.bugs), [11, false, null])
    assert.deepEqual(lane(d.testfix), [0, false, null])
    assert.deepEqual(lane(d.rust), [0, false, null])
    assert.deepEqual([d.tools.queue.count, d.tools.runner.running, d.tools.runner.item, d.tools.flight.stage], [2, true, 'The groom runs once a day', 'build'])
  } finally {
    rmSync(w.root, { recursive: true })
  }
})

test("a program that is not built: the board's read says why, in a line", () => {
  const w = caseWorld('day', { link: false })
  try {
    assert.equal(boardOf({ t: w.t }), 'the devboard program is not built')
  } finally {
    rmSync(w.root, { recursive: true })
  }
})

test('builder 2 down is a problem only with two builders', () => {
  const gone = without(world(), 'pr-watch-rust-2')
  assert.deepEqual(lines(lanesRun, gone), ['the second Rust runner is not running · watchdog'])
  assert.deepEqual(lines(lanesRun, { ...gone, builders: 1 }), [])
})
