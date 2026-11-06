// The cargo check's world for real (cargo.ts): fmt --check, clippy, nextest and the doctests in the fix folder's workspace, each appended to
// the log; the first that fails stops the rest. Cargo by its path, never through PATH.
import { appendFileSync, closeSync, existsSync, mkdirSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { CARGO_MISSING, failedTests } from './cargo.ts'
import { queueFlakes } from './bugitems.ts'
import { hold } from './hold.ts'
import { rustRoot } from './rustroot.mjs'
import { lockWorld } from './lockworld.mjs'
import { bugWorld, ownEnv, sayer } from './world.mjs'

const CARGO = join(homedir(), '.cargo', 'bin', 'cargo')
const FREE = [['fmt', ['fmt', '--check']], ['clippy', ['clippy', '--all-targets', '--', '-D', 'warnings']]]
const LOCKED = [['test', ['nextest', 'run', '--no-fail-fast']], ['doctest', ['test', '--doc']]]   // the test steps, under the lock; nextest runs no doctests; --no-fail-fast: a failure never leaves tests unrun

// One full cargo test run at a time on this Mac: one lock, beside cargo's own (worktrees have their own state/)
export const CARGO_LOCK = join(homedir(), '.cargo', 'prw-test.lock')

// Takes the lock for <what> ("cargo tests of abc1234"); a wait is said in queue.log and, with <log>, in that log too.
// Returns the call that lets go: use it in a finally
export function takeCargoLock(f, what, log = '', lock = CARGO_LOCK) {
  mkdirSync(dirname(lock), { recursive: true })   // ~/.cargo may not be there yet
  const world = lockWorld(f)
  const queueSay = sayer(f)
  world.say = (line) => {
    queueSay(line)
    if (log) appendFileSync(log, line.trim() + '\n')
  }
  hold(world, lock, String(process.pid), { who: f.who, what, next: `runs ${what}` })
  return () => rmSync(lock, { recursive: true, force: true })
}

// Flaky tests of <sha> ("binary name" pairs): flaky.log and a bug item, as the Python suite's (queueFlakes)
export const flakyTests = (f, sha, tests) =>
  queueFlakes(bugWorld(f), sha, tests.map((t) => `FAIL ${t.replace(' ', '::')}: failed in the full run, passed alone`))

// "took 3m 12s": how long a cargo step ran, so a slow check shows where its time went
export const took = (ms) => {
  const s = Math.round(ms / 1000)
  return s < 60 ? `took ${s}s` : `took ${Math.floor(s / 60)}m ${s % 60}s`
}
const clock = () => new Date().toTimeString().slice(0, 8)

const JOBS = 4                                      // the rerun's tests at once, as the Python suite's

// The tests that failed in nextest's run, run once more alone, 4 at a time (the maintainer, 2026-11-02: a loaded Mac
// failed 10 tests that passed alone); the ones that fail again. <tests> are "binary name" pairs
function rerunAlone(fix, tests, log, cargo) {
  const filter = tests.map((t) => t.split(' ')).map(([bin, name]) => `(binary_id(=${bin}) & test(=${name}))`).join(' | ')
  const again = `${log}.rerun`
  appendFileSync(log, `rerunning ${tests.length} failed test(s) alone, ${JOBS} at a time (see ${again})\n`)
  const fd = openSync(again, 'w')
  const ran = spawnSync(cargo, ['nextest', 'run', '--no-fail-fast', '--test-threads', String(JOBS), '-E', filter],
    { cwd: rustRoot(fix), env: ownEnv({}), stdio: ['ignore', fd, fd] })
  closeSync(fd)
  if (ran.status === 0) return []
  const still = failedTests(readFileSync(again, 'utf8'))
  return still.length ? still : tests              // it named none (it did not start): the first failures stand
}

// The failing steps of cargo in <fix>/rust, one at most (the first); [CARGO_MISSING] when cargo is not installed.
// Failed tests rerun alone once; those that pass then are flakes: <onFlakes>(tests) names them, the step passes
// when none fails twice
export function runCargo(fix, log, cargo = CARGO, around = (run) => run(), onFlakes = () => {}) {
  mkdirSync(dirname(log), { recursive: true })
  writeFileSync(log, '')
  if (!existsSync(cargo)) {
    appendFileSync(log, `${cargo}: not found\n`)
    return [CARGO_MISSING]
  }
  const step = ([name, args]) => {
    appendFileSync(log, `$ cargo ${args.join(' ')} (${clock()})\n`)
    const began = Date.now()
    const fd = openSync(log, 'a')
    const ran = spawnSync(cargo, args, { cwd: rustRoot(fix), env: ownEnv({}), stdio: ['ignore', fd, fd] })
    closeSync(fd)
    appendFileSync(log, `${took(Date.now() - began)}\n`)
    if (ran.error) appendFileSync(log, `${cargo}: ${ran.error.message}\n`)
    return ran.status === 0 ? [] : [name, ...failedTests(readFileSync(log, 'utf8'))]   // the step, then the tests nextest named
  }
  const firstFailing = (steps) => {
    for (const s of steps) {
      let bad = step(s)
      if (bad[0] === 'test' && bad.length > 1) {
        const still = rerunAlone(fix, bad.slice(1), log, cargo)
        const flakes = bad.slice(1).filter((t) => !still.includes(t))
        if (flakes.length) onFlakes(flakes)
        bad = still.length ? ['test', ...still] : []
      }
      if (bad.length) return bad
    }
    return []
  }
  const bad = firstFailing(FREE)
  return bad.length ? bad : around(() => firstFailing(LOCKED))
}
