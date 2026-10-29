// run-queue.sh board-window: the dev board's window opens (/devboard runs it, with no Claude turn). The window is the
// Rust crate board-window/ (DECISIONS "The dev board is a window of its own"). One window at a time: its pid file in
// state/ says it runs. Cargo builds it first (a no-op when nothing changed), then it starts. It runs on its own, apart from the
// session that opened it; what it says goes to state/board-window.log.
import { spawn } from 'node:child_process'
import { closeSync, mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '',
  help: "the dev board's window opens (/devboard): one at a time, built first (nothing is built when nothing changed).",
}

const alive = (pid) => {
  try {
    process.kill(pid, 0)
    return true
  } catch (error) {
    return error.code === 'EPERM'
  }
}

// Whether the pid file names a window that runs now
function runs(pidFile) {
  try {
    const pid = Number(readFileSync(pidFile, 'utf8').trim())
    return Number.isInteger(pid) && pid > 0 && alive(pid)
  } catch {
    return false
  }
}

// Opens the window; says what it did. Cargo builds first every time (it does nothing when nothing changed, so a change to
// board-window/ shows at the next /devboard); a failed build leaves the program there is. Its pid is written here at once,
// so a second /devboard during a build opens nothing more (the window writes it again, the same pid, as the shell execs it). <start>: how a program starts apart from this one (spawn's shape; a test's stand-in)
export function open(tools, start = spawn, home = process.env.HOME || homedir()) {
  const state = join(tools, 'state')
  if (runs(join(state, 'board-window.pid'))) return 'open already'
  const crate = join(tools, 'board-window')
  const program = join(crate, 'target', 'release', 'board-window')
  mkdirSync(state, { recursive: true })
  const log = openSync(join(state, 'board-window.log'), 'a')
  const cargo = join(home, '.cargo', 'bin', 'cargo')
  // the shell builds, then starts it, so this one ends at once
  const argv = ['/bin/sh', '-c', '"$1" build --release --manifest-path "$2"; exec "$3" "$4"', 'sh', cargo, join(crate, 'Cargo.toml'), program, tools]
  const child = start(argv[0], argv.slice(1), { detached: true, stdio: ['ignore', log, log], cwd: tools })
  if (child.pid) writeFileSync(join(state, 'board-window.pid'), String(child.pid))
  child.unref()
  closeSync(log)
  return 'opening'
}

export const main = () => {
  console.log(open(folders().t))
}
