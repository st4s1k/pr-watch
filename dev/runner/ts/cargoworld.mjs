// The cargo check's world for real (cargo.ts): fmt --check, clippy, nextest and the doctests in the fix folder's rust/, each appended to
// the log; the first that fails stops the rest. Cargo by its path, never through PATH.
import { appendFileSync, closeSync, existsSync, mkdirSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { CARGO_MISSING, failedTests } from './cargo.ts'
import { hold } from './hold.ts'
import { lockWorld } from './lockworld.mjs'
import { ownEnv, sayer } from './world.mjs'

const CARGO = join(homedir(), '.cargo', 'bin', 'cargo')
const FREE = [['fmt', ['fmt', '--check']], ['clippy', ['clippy', '--all-targets', '--', '-D', 'warnings']]]
const LOCKED = [['test', ['nextest', 'run']], ['doctest', ['test', '--doc']]]   // the test steps, under the lock; nextest runs no doctests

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

// The failing steps of cargo in <fix>/rust, one at most (the first); [CARGO_MISSING] when cargo is not installed
export function runCargo(fix, log, cargo = CARGO, around = (run) => run()) {
  mkdirSync(dirname(log), { recursive: true })
  writeFileSync(log, '')
  if (!existsSync(cargo)) {
    appendFileSync(log, `${cargo}: not found\n`)
    return [CARGO_MISSING]
  }
  const step = ([name, args]) => {
    appendFileSync(log, `$ cargo ${args.join(' ')}\n`)
    const fd = openSync(log, 'a')
    const ran = spawnSync(cargo, args, { cwd: join(fix, 'rust'), env: ownEnv({}), stdio: ['ignore', fd, fd] })
    closeSync(fd)
    if (ran.error) appendFileSync(log, `${cargo}: ${ran.error.message}\n`)
    return ran.status === 0 ? [] : [name, ...failedTests(readFileSync(log, 'utf8'))]   // the step, then the tests nextest named
  }
  const firstFailing = (steps) => {
    for (const s of steps) {
      const bad = step(s)
      if (bad.length) return bad
    }
    return []
  }
  const bad = firstFailing(FREE)
  return bad.length ? bad : around(() => firstFailing(LOCKED))
}
