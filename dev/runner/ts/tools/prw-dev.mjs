// run-queue.sh prw-dev: the dev board's window opens (the PR Watch (Devboard) app does the same). The window is the
// Rust crate board-window/ (DECISIONS "The dev board is a window of its own"). One window at a time: its pid file in
// state/ says it runs (the window itself holds state/prw-dev.lock, once.rs); a second start writes
// state/prw-dev.front, which the open window sees and comes to the front. Cargo builds it first (a no-op when
// nothing changed), then it starts. It runs on its own, apart from the session that opened it; what it says goes to
// state/prw-dev.log. `restart [x,y,w,h]` (the window's own button,
// "Restart to update"): builds first and starts only after a good build, at the old window's place, though a window runs
// (the old one closes itself after the answer).
import { spawn, spawnSync } from 'node:child_process'
import { closeSync, mkdirSync, openSync, readFileSync, readlinkSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[restart] [place]',
  help: "the dev board's window opens (the PR Watch (Devboard) app does the same): one at a time, built first (nothing is built when nothing changed). restart [x,y,w,h]: builds, then opens a new one at that place although one runs (the window's Restart to update).",
}

// What a second start says (the same words as the window's own, once.rs)
export const ALREADY = 'The devboard is already open: brought it to the front.'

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

// The program to start: the app's own (its link in /Applications points at this crate's program), so a restart
// started from the app stays the app in the Dock; else the crate's program
export function program(crate, apps = '/Applications') {
  const own = join(crate, 'target', 'release', 'prw-dev')
  const app = join(apps, 'PR Watch (Devboard).app', 'Contents', 'MacOS', 'prw-dev')
  try {
    return readlinkSync(app) === own ? app : own
  } catch {
    return own
  }
}

// Opens the window; says what it did. Cargo builds first every time (it does nothing when nothing changed, so a change to
// board-window/ shows at the next start); a failed build leaves the program there is. Its pid is written here at once,
// so a second start during a build opens nothing more (the window writes it again, the same pid, as the shell execs it). <start>: how a program starts apart from this one (spawn's shape; a test's stand-in)
export function open(tools, start = spawn, home = process.env.HOME || homedir(), apps = '/Applications') {
  const state = join(tools, 'state')
  if (runs(join(state, 'prw-dev.pid'))) {
    writeFileSync(join(state, 'prw-dev.front'), String(Date.now())) // the open window watches this file and comes to the front
    return ALREADY
  }
  const crate = join(tools, 'board-window')
  const exe = program(crate, apps)
  mkdirSync(state, { recursive: true })
  const log = openSync(join(state, 'prw-dev.log'), 'a')
  const cargo = join(home, '.cargo', 'bin', 'cargo')
  // the shell builds, then starts it, so this one ends at once
  const argv = ['/bin/sh', '-c', '"$1" build --release --manifest-path "$2"; exec "$3" "$4"', 'sh', cargo, join(crate, 'Cargo.toml'), exe, tools]
  const child = start(argv[0], argv.slice(1), { detached: true, stdio: ['ignore', log, log], cwd: tools })
  if (child.pid) writeFileSync(join(state, 'prw-dev.pid'), String(child.pid))
  child.unref()
  closeSync(log)
  return 'opening'
}

// The last error line of cargo's words: the last one that starts "error", else the last that says anything
export const lastError = (said) => {
  const lines = String(said || '').split('\n').map((l) => l.trim()).filter(Boolean)
  return [...lines].reverse().find((l) => l.startsWith('error')) || lines.at(-1) || 'the build failed'
}

// Builds, then starts the program apart from this one, at <place> ("x,y,w,h", the old window's) when it is given,
// whatever the pid file says (no place: the word "restart" stands for it, so the new window still waits for the old
// one's lock). The pid file keeps the old window's pid until the new one holds the lock, so once.rs can stop it. A failed build starts nothing. <start>, <build>: spawn's and spawnSync's shapes (a test's stand-ins)
export function restart(tools, place, start = spawn, build = spawnSync, home = process.env.HOME || homedir(), apps = '/Applications') {
  const state = join(tools, 'state')
  const crate = join(tools, 'board-window')
  const cargo = join(home, '.cargo', 'bin', 'cargo')
  const built = build(cargo, ['build', '--release', '--manifest-path', join(crate, 'Cargo.toml')], { cwd: tools, encoding: 'utf8' })
  if (built.status !== 0) return { failed: lastError(built.stderr) }
  mkdirSync(state, { recursive: true })
  const log = openSync(join(state, 'prw-dev.log'), 'a') // the child writes to the log, never to a pipe: the caller does not wait for it
  const child = start(program(crate, apps), [tools, place || 'restart'], { detached: true, stdio: ['ignore', log, log], cwd: tools })
  child.unref()
  closeSync(log)
  return 'restarted'
}

export const main = (args = [], tools = folders().t, start, build) => {
  if (args[0] !== 'restart') {
    console.log(open(tools))
    return 0
  }
  const done = restart(tools, args[1], start, build)
  if (done.failed) {
    console.error(done.failed)
    return 1
  }
  console.log(done)
  return 0
}
