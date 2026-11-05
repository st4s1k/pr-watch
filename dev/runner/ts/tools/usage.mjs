// run-queue.sh usage [--gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO |
// --calibrate W F WEEK_RESET WINDOW_RESET]: Claude usage on this Mac, the usage gate before a build (exit 2: it waits).
// It runs in Rust (board-window/src/cmds/usage/, as `prw-dev run usage`): this hands the words to the program last built
// (never builds one: the gate's ask holds a lock, and a hook has 2 minutes), so the runners and the hooks that call the tool by
// node change nothing. run-queue.sh usage builds first. Its exit status is the program's.
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { programOf } from '../boardread.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[--gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO | --calibrate W F WEEK_RESET WINDOW_RESET]',
  help: 'Claude usage on this Mac in % of the week; --gate is the usage gate before a build (exit 2: it waits). All of it runs in Rust\n' +
    '(prw-dev run usage).',
}

// What a program with `usage --gate` in Rust has in it (its help line). An older one hands the word back to this tool: never run
export const GATE_MARK = '--gate [POINTS] [--cost C]'
export const NONE = 'the devboard program is not built: run-queue.sh progress builds it'
export const OLD = 'the devboard program is older than usage --gate in Rust: build it (run-queue.sh progress)'

// <run>: spawnSync's shape (a test's stand-in)
export function main(args, tools = folders().t, run = spawnSync) {
  const path = programOf(tools)
  if (!existsSync(path) || !readFileSync(path).includes(GATE_MARK)) {
    console.error(existsSync(path) ? OLD : NONE)
    return 1
  }
  return run(path, ['run', 'usage', ...args], { stdio: 'inherit', env: { ...process.env, PR_WATCH_TOOLS: tools } }).status ?? 1
}
