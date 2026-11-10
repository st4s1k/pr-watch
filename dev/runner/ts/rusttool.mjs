// The dev tools that run in Rust (board-window/src/cmds/, as `prw-dev run <name>`): node hands their words to the program last
// built, so hooks, skills and the runners that call them through cli.mjs change nothing. Its exit status is the program's.
// A program that lacks the command (older than the move) exits 75: it is built once and asked again, except `usage`, which
// never builds (the gate's ask holds a lock, and a hook has 2 minutes). Run by cli.mjs.
import { spawnSync } from 'node:child_process'
import { closeSync, existsSync, mkdirSync, openSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { programOf } from './boardread.mjs'

export const RUST = new Set(['usage', 'progress', 'health-check', 'tools-flight', 'live'])
export const QUEUEDIR_MOVES = new Set(['ensure', 'done', 'drop', 'remove', 'park', 'unpark', 'retry', 'pin', 'later', 'move', 'queue-it'])   // queuedir's verbs in Rust

// Whether `prw-dev run <name> <args>` runs this call: a Rust tool, or one of queuedir's moves (its other verbs are node's)
export const handed = (name, args) => RUST.has(name) || (name === 'queuedir' && QUEUEDIR_MOVES.has(args[0]))
const LACKS = 75                                    // run-queue.sh's word for "the program has no such command"

// Builds the program once, its words appended to state/prw-dev.log. <run>: spawnSync's shape (a test's stand-in)
function build(tools, run, home) {
  mkdirSync(join(tools, 'state'), { recursive: true })
  const log = openSync(join(tools, 'state', 'prw-dev.log'), 'a')
  try {
    run(join(home, '.cargo', 'bin', 'cargo'), ['build', '-q', '--release', '--manifest-path', join(tools, 'board-window', 'Cargo.toml')],
      { stdio: ['ignore', log, log] })
  } finally {
    closeSync(log)
  }
}

// `prw-dev run <name> <args>` in the tools folder <tools>; its exit status. <run>: spawnSync's shape
export function hand(name, args, tools, run = spawnSync, home = process.env.HOME || homedir()) {
  const program = programOf(tools)
  if (!existsSync(program)) {
    console.error('the devboard program is not built: dev/setup.sh board builds it')
    return 1
  }
  const ask = () => run(program, ['run', name, ...args], { stdio: 'inherit', env: { ...process.env, PR_WATCH_TOOLS: tools } }).status ?? 1
  let status = ask()
  if (status === LACKS && name !== 'usage') {
    build(tools, run, home)
    status = ask()
  }
  if (status !== LACKS) return status
  console.error(`prw-dev has no ${name} yet: build it (dev/setup.sh board)`)
  return 1
}
