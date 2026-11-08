// What went wrong in a lane (runner/ts/trouble.ts, devboard/hooks/reader/hang.ts) on made-up lines and processes: the
// newest stop that is not the maintainer's, the first release that failed, and what is stuck: a ship's Check past
// three times its usual time (at least 10 min) with its lane quiet, known by its process, a Release within its usual
// time not, a push that waits for GitHub or for the other runner's turn at the ship lock not, a fix session not while
// held, a build (beside a ship that waits), a suite, a triage and a health check that hangs; nothing while the lane
// writes lines, the session's steps go on (a build 18 min old with a step 1 min ago) or the Claude sessions are held,
// nor a suite that slept most of its time (52 min old, 48 of them asleep).
// The watchdog acting on it: watchdog.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { mtime } from '../codestamp.mjs'
import { ended, lifeFiles, lookOf, stopIn, stuckIn } from '../../../devboard/hooks/reader/lanehang.ts'
import { LANES, laneLines } from '../../../devboard/hooks/reader/watchlanes.ts'
import { releaseIn } from '../trouble.ts'
import { ago, NOW, proc } from './watchkit.mjs'

const lane = (key) => LANES.find((l) => l.key === key)

// What the watchdog sees of <key>'s lane: <log>, the processes (all of them the lane's), held or not, the other
// runner's turn at the ship lock or not, its sessions' newest steps by label, the Mac's sleep (sleep.ts's notes), when it
// was last seen held (<heldAt>, minutes ago)
function look(key, log, { procs = [], held = false, theirLock = false, steps = new Map(), asleep = [], heldAt = null } = {}) {
  return { lines: laneLines(log)[key], log, now: new Date(NOW * 1000), table: procs, tree: new Set(procs.map((p) => p.pid)),
    held, theirLock, lock: '', steps, asleep, heldAt: heldAt === null ? null : stepAgo(heldAt) }
}

const stepAgo = (minutes) => new Date((NOW - minutes * 60) * 1000)   // a session's newest step, <minutes> ago

const SHIPS = [ago(600, 'start: Old.'), ago(590, '  build session: READY d0828dd1 Old.'), ago(590, '  d0828dd parses'),
  ago(589, '  pushed d0828dd to main'), ago(586, '  released v1.80.0'), ago(250, 'start: New.'),
  ago(241, '  build session: READY 3cf1224abc New.')]
const ship = (minutes) => [proc('101', '100', 600, 'node cli.mjs loop'), proc('102', '101', minutes, 'node cli.mjs ship 3cf1224abc /x/a')]

test("the newest stop is trouble unless it is the maintainer's or the end; sub-lines are no stop", () => {
  const lines = [ago(5, 'stopping: x'), ago(4, '  a sub-line, stopping'), ago(3, 'start: y')]
  assert.deepEqual(stopIn(lines, 0), { n: 0, line: lines[0] })
  assert.equal(stopIn(lines, 1), null)              // handled already
  assert.equal(stopIn([...lines, ago(1, 'stopped (STOP file)')], 0), null)
  assert.equal(stopIn([...lines, ago(1, 'the queue is empty: nothing to build')], 0), null)
})

test('the first release that failed, from the line given on', () => {
  const lines = [ago(5, '  release v1.2.3 failed (see a)'), ago(4, '  released v1.2.4'), ago(3, '  release v1.2.5 failed (see b)')]
  assert.deepEqual(releaseIn(lines, 0), { n: 0, line: lines[0], version: 'v1.2.3' })
  assert.equal(releaseIn(lines, 1)?.version, 'v1.2.5')
  assert.equal(releaseIn(lines, 3), null)
})

test('a ship whose Check runs 4 h with no line is stuck; one at 5 min, or with a line a minute ago, is not', () => {
  assert.deepEqual(stuckIn(lane('runner'), look('runner', SHIPS, { procs: ship(240) })),
    { stage: 'Check', since: new Date((NOW - 240 * 60) * 1000), usual: 0, sha: '3cf1224abc', id: '102 3cf1224abc', step: null })
  assert.equal(stuckIn(lane('runner'), look('runner', SHIPS, { procs: ship(5) })), null)
  assert.equal(stuckIn(lane('runner'), look('runner', [...SHIPS, ago(1, 'start: Next.')], { procs: ship(240) })), null)
})

test('a Release within its usual time is not stuck, one far past it is; a push waiting for GitHub never is', () => {
  const pushed = [...SHIPS, ago(9, '  3cf1224 parses'), ago(8, '  pushed 3cf1224 to main')]
  assert.equal(stuckIn(lane('runner'), look('runner', pushed, { procs: ship(10) })), null)
  const late = [...SHIPS, ago(39, '  3cf1224 parses'), ago(38, '  pushed 3cf1224 to main')]
  assert.equal(stuckIn(lane('runner'), look('runner', late, { procs: ship(40) }))?.stage, 'Release')
  const waits = [...SHIPS, ago(59, '  3cf1224 parses'), ago(58, '  push failed (GitHub not reachable?): trying again every 1 min')]
  assert.equal(stuckIn(lane('runner'), look('runner', waits, { procs: ship(60) })), null)
  assert.equal(stuckIn(lane('runner'), look('runner', late, { procs: ship(40), theirLock: true })), null)   // the other's turn
})

test('a fix session after a failed check is stuck past its usual time, not while the sessions are held', () => {
  const fixing = [...SHIPS, ago(120, '  3cf1224 does not parse: a.py')]
  assert.deepEqual(stuckIn(lane('runner'), look('runner', fixing, { procs: ship(121) }))?.usual, 20)
  assert.equal(stuckIn(lane('runner'), look('runner', fixing, { procs: ship(121), held: true })), null)
})

test('a ship stuck is known by its process, though ps says a second more at each look; the next ship is another', () => {
  const one = stuckIn(lane('runner'), look('runner', SHIPS, { procs: ship(240) }))
  const two = stuckIn(lane('runner'), look('runner', SHIPS, { procs: [ship(240)[0], { ...ship(240)[1], secs: 240 * 60 + 1 }] }))
  const next = stuckIn(lane('runner'), look('runner', SHIPS, { procs: [ship(240)[0], { ...ship(240)[1], pid: '105' }] }))
  assert.deepEqual([one?.id, two?.id, next?.id], ['102 3cf1224abc', '102 3cf1224abc', '105 3cf1224abc'])
})

test('a runner said why it ended when its newest line of its own is a stop; the steps under it do not count', () => {
  assert.equal(ended([ago(5, 'start: x'), ago(4, 'stopped (STOP file)'), ago(2, '  pushed abc1234 to main')]), true)
  assert.equal(ended([ago(5, 'stopping: old'), ago(4, 'start: x'), ago(2, '  build session: READY abc1234 x')]), false)
  assert.equal(ended([ago(5, 'stopping: old'), ago(4, 'no bugs queued; looking again in 5 min')]), false)   // started since
  assert.equal(ended([ago(4, "the tools' queue is empty: waiting for an item")]), false)   // idle, not ended
})

test("the bug runner's ship is its own lane's: its tag taken off", () => {
  const bugs = SHIPS.map((l) => l.slice(0, 17) + '[bugs] ' + l.slice(17))
  assert.equal(stuckIn(lane('runner'), look('bugs', bugs, { procs: ship(240) }))?.stage, 'Check')
  assert.equal(stuckIn(lane('runner'), look('runner', bugs, { procs: ship(240) }))?.usual, 1)   // no checks of its own
})

test('a build past three times its usual time is stuck, beside a ship that waits for GitHub too; not while held', () => {
  const build = [proc('101', '100', 200, 'node cli.mjs loop'), proc('102', '101', 120, 'node --no-warnings /t/runner/ts/cli.mjs live /t/s/1-build.txt build'),
    proc('103', '101', 120, 'claude -p # Who does what')]
  const lines = [ago(400, 'start: A.'), ago(390, '  build session: READY abc1234 A.'), ago(120, 'start: B.')]
  assert.equal(stuckIn(lane('runner'), look('runner', lines, { procs: build }))?.stage, 'Build')
  assert.equal(stuckIn(lane('runner'), look('runner', lines, { procs: build, held: true })), null)
  assert.equal(stuckIn(lane('runner'), look('runner', lines, { procs: build.slice(0, 1) })), null)   // no build session runs
  const waits = [...lines.slice(0, 2), ago(119, '  abc1234 parses'), ago(118, '  push failed (GitHub not reachable?): x'),
    lines[2]]
  const both = [...build, proc('104', '101', 120, 'node cli.mjs ship abc1234def /x/a')]
  assert.equal(stuckIn(lane('runner'), look('runner', waits, { procs: both }))?.stage, 'Build')
})

test('the tests job, the errors triage and the health check stuck', () => {
  const suite = [ago(400, 'tests v1.79.0: the full suite, beside the builds'), ago(355, '  suite abc1234: ALL CHECKS PASSED · 45 min'),
    ago(354, 'tests v1.79.0: passed'), ago(200, 'tests v1.80.0: the full suite, beside the builds')]
  assert.equal(stuckIn(lane('tests'), look('tests', suite))?.stage, 'suite')
  assert.equal(stuckIn(lane('tests'), look('tests', suite.slice(0, 3))), null)
  const triage = [ago(60, 'errors: 2 new: a, b')]
  assert.equal(stuckIn(lane('errors'), look('errors', triage))?.stage, 'triage')
  assert.equal(stuckIn(lane('errors'), look('errors', [...triage, ago(50, 'errors:   triage session: READY')])), null)
  const health = (minutes) => [proc('101', '100', 600, 'node cli.mjs health-loop'),
    proc('102', '101', minutes, '/opt/homebrew/bin/node --no-warnings /t/runner/ts/cli.mjs health-check')]
  assert.equal(stuckIn(lane('health'), look('health', [], { procs: health(11) }))?.stage, 'health check')
  assert.equal(stuckIn(lane('health'), look('health', [], { procs: health(1) })), null)
  assert.equal(stuckIn(lane('health'), look('health', [], { procs: health(11).slice(0, 1) })), null)   // between two checks
})

test("a suite past its usual time whose suite log grew a minute ago is not stuck; one whose log stopped is", () => {
  const suite = [ago(400, 'tests v1.79.0: the full suite, beside the builds'), ago(355, '  suite abc1234: ALL CHECKS PASSED · 15 min'),
    ago(354, 'tests v1.79.0: passed'), ago(60, 'tests v1.80.0: the full suite, beside the builds')]
  const dir = '/t/dev'
  const procs = [proc('101', '100', 3600, `node --no-warnings ${dir}/runner/ts/cli.mjs tests`)]
  const at = (minutes) => ({ ...look('tests', suite, { procs }), report: new Date((NOW - minutes * 60) * 1000) })
  assert.deepEqual(lifeFiles(procs, new Set(['101'])), [`${dir}/sessions/suite-*.log`])
  assert.equal(stuckIn(lane('tests'), at(1)), null)
  assert.equal(stuckIn(lane('tests'), at(50))?.stage, 'suite')
})

test('a suite 52 min old (usually 15) with 48 min of sleep is not stuck; the same suite with no sleep is', () => {
  const suite = [ago(400, 'tests v1.79.0: the full suite, beside the builds'), ago(385, '  suite abc1234: ALL CHECKS PASSED · 15 min'),
    ago(384, 'tests v1.79.0: passed'), ago(52, 'tests v1.80.0: the full suite, beside the builds')]
  const slept = [{ at: NOW - 53 * 60, slept: 600 }, { at: NOW - 49 * 60, slept: 600 }, { at: NOW, slept: 600 + 48 * 60 }]
  assert.equal(stuckIn(lane('tests'), look('tests', suite, { asleep: slept })), null)
  assert.equal(stuckIn(lane('tests'), look('tests', suite))?.stage, 'suite')
  const before = [{ at: NOW - 400 * 60, slept: 600 }, { at: NOW - 53 * 60, slept: 600 + 300 * 60 }, { at: NOW, slept: 600 + 300 * 60 }]
  assert.equal(stuckIn(lane('tests'), look('tests', suite, { asleep: before }))?.stage, 'suite')   // it slept before the suite
})

test("a suite 60 min old (usually 15) whose report file grew 1 min ago is not stuck; one whose file stopped is", () => {
  const log = [ago(400, 'tests v1.79.0: the full suite, beside the builds'), ago(385, '  suite abc1234: ALL CHECKS PASSED · 15 min'),
    ago(384, 'tests v1.79.0: passed'), ago(60, 'tests v1.80.0: the full suite, beside the builds')]
  const file = '/var/folders/x/T/pr-watch-run.Ab12Cd34.report'
  const table = [proc('201', '200', 3600, `tee ${file}`)]
  const seen = { log, own: laneLines(log), table, held: false, now: new Date(NOW * 1000), pid: '', lock: '', asleep: [] }
  const at = (minutes) => lookOf(lane('tests'), seen, () => new Set(['201']), () => '', (p) => (p === file ? (NOW - minutes * 60) * 1000 : null))
  assert.equal(stuckIn(lane('tests'), at(1)), null)
  assert.equal(stuckIn(lane('tests'), at(50))?.stage, 'suite')
  assert.equal(stuckIn(lane('tests'), lookOf(lane('tests'), seen, () => new Set(['201']), () => ''))?.stage, 'suite')   // no file: by time
})

test("a build 18 min old (usually 6) with a step 1 min ago is not stuck; its last step 18 min old, it is", () => {
  const build = [proc('101', '100', 200, 'node cli.mjs loop'), proc('102', '101', 18, 'node --no-warnings /t/runner/ts/cli.mjs live /t/s/2-build.txt build'),
    proc('103', '101', 18, 'claude -p # Who does what')]
  const lines = [ago(400, 'start: A.'), ago(394, '  build session: READY abc1234 A.'), ago(18, 'start: B.')]
  const at = (minutes) => look('runner', lines, { procs: build, steps: new Map([['build', stepAgo(minutes)]]) })
  assert.equal(stuckIn(lane('runner'), at(1)), null)
  assert.deepEqual(stuckIn(lane('runner'), at(18))?.step, stepAgo(18))
  assert.equal(stuckIn(lane('runner'), look('runner', lines, { procs: build }))?.stage, 'Build')   // no steps seen
})

test("a fix, a rebase or a triage session's steps keep it from stuck; another session's steps do not", () => {
  const fixing = [...SHIPS, ago(120, '  3cf1224 does not parse: a.py')]
  const fix = (label) => look('runner', fixing, { procs: ship(121), steps: new Map([[label, stepAgo(1)]]) })
  assert.equal(stuckIn(lane('runner'), fix('fix')), null)
  assert.equal(stuckIn(lane('runner'), fix('build'))?.stage, 'Check')          // the build beside it is not its session
  const parsing = look('runner', SHIPS, { procs: ship(240), steps: new Map([['build', stepAgo(1)]]) })
  assert.equal(stuckIn(lane('runner'), parsing)?.stage, 'Check')               // a parse check is no session
  const rebasing = [...SHIPS, ago(120, '  3cf1224 parses'), ago(119, '  3cf1224 clashes with main: a rebase session')]
  const rebase = (label) => look('runner', rebasing, { procs: ship(121), steps: new Map([[label, stepAgo(1)]]) })
  assert.equal(stuckIn(lane('runner'), rebase('rebase')), null)
  assert.equal(stuckIn(lane('runner'), rebase('fix'))?.stage, 'Push')
  const triage = [ago(60, 'errors: 2 new: a, b')]
  assert.equal(stuckIn(lane('errors'), look('errors', triage, { steps: new Map([['triage', stepAgo(2)]]) })), null)
})

test("a ship's Tests 60 min old, its report gone, is not stuck while its tests log was written to a minute ago", () => {
  const log = [ago(70, 'start: A.'), ago(61, '  build session: READY abc1234def A.'), ago(59, '  abc1234 runs its changed files\' tests')]
  const dir = '/t/dev'
  const table = [proc('101', '100', 3600, `node ${dir}/runner/ts/cli.mjs ship abc1234def`)]
  const seen = { log, own: laneLines(log), table, held: false, now: new Date(NOW * 1000), pid: '', lock: '', asleep: [] }
  const at = (path, minutes) => lookOf(lane('runner'), seen, () => new Set(['101']), () => '',
    (p) => (p === path ? (NOW - minutes * 60) * 1000 : null))
  assert.deepEqual(lifeFiles(table, new Set(['101'])), [`${dir}/sessions/tests-abc1234.log`, `${dir}/sessions/tests-abc1234-main.log`,
    `${dir}/sessions/cargo-abc1234.log`])
  assert.equal(stuckIn(lane('runner'), at(`${dir}/sessions/tests-abc1234-main.log`, 1)), null)
  assert.equal(stuckIn(lane('runner'), at(`${dir}/sessions/tests-abc1234.log`, 1)), null)
  assert.equal(stuckIn(lane('runner'), at(`${dir}/sessions/tests-abc1234.log`, 50))?.stage, 'Tests')
})

test("a ship's Push 42 min old (usually 14) whose tree gained a process 1 min ago, or whose cargo log grew, is not stuck; neither, it is", () => {
  const log = [ago(70, 'start: A.'), ago(61, '  build session: READY abc1234def A.'), ago(55, '  abc1234 passes cargo'),
    ago(48, '  abc1234 parses'), ago(42, '  abc1234 passes its changed files\' tests')]
  const dir = '/t/dev'
  const table = [proc('101', '100', 2500, `node ${dir}/runner/ts/cli.mjs ship abc1234def`), proc('102', '101', 60, 'cargo nextest run')]
  const seen = (firstSeen) => ({ log, own: laneLines(log), table, held: false, now: new Date(NOW * 1000), pid: '', lock: '', asleep: [], firstSeen })
  const at = (firstSeen, mtimeOf) => lookOf(lane('runner'), seen(firstSeen), () => new Set(['101', '102']), () => '', mtimeOf)
  assert.equal(stuckIn(lane('runner'), at({ 101: NOW - 3000, 102: NOW - 60 }))?.stage === undefined, true)     // a new process
  assert.equal(stuckIn(lane('runner'), at({ 101: NOW - 3000, 102: NOW - 1800 }))?.stage, 'Push')              // none new for 30 min
  assert.ok(lifeFiles(table, new Set(['101'])).includes(`${dir}/sessions/cargo-abc1234.log`))
  const cargo = (p) => (p === `${dir}/sessions/cargo-abc1234.log` ? (NOW - 60) * 1000 : null)
  assert.equal(stuckIn(lane('runner'), at({ 101: NOW - 3000, 102: NOW - 1800 }, cargo)), null)                 // the log grew
})

test('a triage that sat held (a network pause) is stuck only when quiet past its time after the hold ended', () => {
  const log = [ago(140, 'errors: 2 new: a, b'), ago(125, 'errors: paused: Claude not answering; goes on by itself when green')]
  assert.equal(stuckIn(lane('errors'), look('errors', log, { heldAt: 0 })), null)   // the hold ended just now, no "resumed" yet
  assert.equal(stuckIn(lane('errors'), look('errors', log, { heldAt: 38 }))?.stage, 'triage')   // quiet 38 min after it
  assert.equal(stuckIn(lane('errors'), look('errors', log))?.stage, 'triage')   // never held: as before
})

test('mtime of a path with a star is the newest file that fits', () => {
  const d = mkdtempSync(join(tmpdir(), 'mt-'))
  writeFileSync(join(d, 'suite-a.log'), 'x'); writeFileSync(join(d, 'other.log'), 'x')
  assert.equal(mtime(join(d, 'suite-*.log')), statSync(join(d, 'suite-a.log')).mtimeMs)
  assert.equal(mtime(join(d, 'none-*.log')), null)
  rmSync(d, { recursive: true })
})
