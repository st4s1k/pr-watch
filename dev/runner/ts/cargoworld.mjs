// The cargo check's world for real (cargo.ts): fmt --check, clippy, nextest and the doctests in the fix folder's rust/, each appended to
// the log; the first that fails stops the rest. Cargo by its path, never through PATH.
import { appendFileSync, closeSync, existsSync, mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { CARGO_MISSING, failedTests } from './cargo.ts'
import { ownEnv } from './world.mjs'

const CARGO = join(homedir(), '.cargo', 'bin', 'cargo')
const STEPS = [['fmt', ['fmt', '--check']], ['clippy', ['clippy', '--all-targets', '--', '-D', 'warnings']], ['test', ['nextest', 'run']], ['doctest', ['test', '--doc']]]   // nextest runs no doctests

// The failing steps of cargo in <fix>/rust, one at most (the first); [CARGO_MISSING] when cargo is not installed
export function runCargo(fix, log, cargo = CARGO) {
  mkdirSync(dirname(log), { recursive: true })
  writeFileSync(log, '')
  if (!existsSync(cargo)) {
    appendFileSync(log, `${cargo}: not found\n`)
    return [CARGO_MISSING]
  }
  for (const [name, args] of STEPS) {
    appendFileSync(log, `$ cargo ${args.join(' ')}\n`)
    const fd = openSync(log, 'a')
    const ran = spawnSync(cargo, args, { cwd: join(fix, 'rust'), env: ownEnv({}), stdio: ['ignore', fd, fd] })
    closeSync(fd)
    if (ran.error) appendFileSync(log, `${cargo}: ${ran.error.message}\n`)
    if (ran.status !== 0) return [name, ...failedTests(readFileSync(log, 'utf8'))]   // the step, then the tests nextest named
  }
  return []
}
