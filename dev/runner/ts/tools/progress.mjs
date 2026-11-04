// run-queue.sh progress [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]:
// /progress outside the dev board, for the progress skill (it lives in pr-watch's .claude/skills/progress and calls this).
// The program is the dev board's window, a Rust crate (board-window/): `prw-dev progress <tools> <flags>` makes the lines
// from the window's own read (or with --json what the runner's gate reads), with its own git fetch and usage call. Cargo
// builds it first (a no-op when nothing changed); a build that fails says its last error line and the
// program there is runs; none: this ends with 1. Its exit status is this one's.
import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { hasProgress, OLD, programOf } from '../boardread.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]',
  help: '/progress outside the dev board, for the progress skill: the same read as the board in plain lines (the Rust program\n' +
    'prw-dev progress, built first); --json: what the runner reads; --peek: leave the look as it was.',
}

// The last error line of cargo's words: the last one that starts "error", else the last that says anything
const lastError = (said) => {
  const lines = String(said || '').split('\n').map((l) => l.trim()).filter(Boolean)
  return [...lines].reverse().find((l) => l.startsWith('error')) || lines.at(-1) || 'the build failed'
}

// Builds the program and returns where it is; null when there is none, or it is too old to have the command. <build>: spawnSync's
// shape (a test's stand-in)
export function program(tools, build = spawnSync, home = process.env.HOME || homedir()) {
  const cargo = join(home, '.cargo', 'bin', 'cargo')
  const built = build(cargo, ['build', '--release', '--quiet', '--manifest-path', join(tools, 'board-window', 'Cargo.toml')],
    { cwd: tools, encoding: 'utf8' })
  if (built.status !== 0) console.error(lastError(built.stderr))
  const path = programOf(tools)
  if (!existsSync(path)) return null
  if (hasProgress(path)) return path
  console.error(OLD)                                // an older build would open the window
  return null
}

// <run>, <build>: spawnSync's shape (a test's stand-ins)
export function main(args, tools = folders().t, run = spawnSync, build = spawnSync) {
  const path = program(tools, build)
  if (!path) return 1
  return run(path, ['progress', tools, ...args], { stdio: 'inherit' }).status ?? 1
}
