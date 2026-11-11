// Cargo for real, what node keeps of it: its path (never through PATH), the one cargo lock, and a ship's flaky tests
// queued. The cargo check itself is Rust's (board-window/src/ship/cargo.rs and shipworld.rs).
import { appendFileSync, mkdirSync, rmSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { queueFlakes } from './bugitems.ts'
import { hold } from './hold.ts'
import { lockWorld } from './lockworld.mjs'
import { bugWorld, sayer } from './world.mjs'

export const CARGO = join(homedir(), '.cargo', 'bin', 'cargo')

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

// Flaky tests of <sha> ("binary name" pairs): flaky.log and a bug item, as the Python suite's (queueFlakes). The ship's
// cargo check asks through the `flaky-tests` part (parts.mjs)
export const flakyTests = (f, sha, tests) =>
  queueFlakes(bugWorld(f), sha, tests.map((t) => `FAIL ${t.replace(' ', '::')}: failed in the full run, passed alone`))
