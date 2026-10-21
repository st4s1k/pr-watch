// The watchdog's world (runner/ts/watchdog.ts), read and written for real: the switches' world (controlworld.mjs),
// state/STOPPED, queue.log's lines, the clock, a nap that Stop ends, the doctor session in ../pr-watch, the processes
// (ps) and the tmux panes, the waits (Pause, the health check), the Mac's sleep and dark wake, its own code's stamp and
// its restart in its own tmux pane, the flow look's reads and its message to pr-watch-dev (flowworld.mjs).
import { spawnSync } from 'node:child_process'
import { readdirSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { PS, psLines } from '../../devboard/hooks/reader/procs.ts'
import { WATCHDOG, watchdogCommand } from './control.ts'
import { controlWorld } from './controlworld.mjs'
import { flowWorld } from './flowworld.mjs'
import { sessionIn } from './sessionworld.mjs'
import { loopWorld, waitsWorld } from './waitsworld.mjs'
import { clocksSlept, darkWake, noRunner, readText } from './world.mjs'

const out = (cmd, args) => spawnSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).stdout ?? ''

const mtime = (path) => {                           // null when none
  try {
    return statSync(path).mtimeMs
  } catch {
    return null
  }
}

// The newest write of any Claude session's transcript (~/.claude/projects/*/*.jsonl), seconds since 1970; null: none
function claudeWrite() {
  const root = join(homedir(), '.claude', 'projects')
  let newest = null
  try {
    for (const d of readdirSync(root)) {
      for (const n of readdirSync(join(root, d)).filter((n) => n.endsWith('.jsonl'))) {
        const m = mtime(join(root, d, n))
        if (m !== null && (newest === null || m > newest)) newest = m
      }
    }
  } catch {
    return null
  }
  return newest === null ? null : newest / 1000
}

// The watchdog's code: the runner's TypeScript (not its tests) and the board's readers it reads with, each file's
// name, time and size in one line
function codeStamp(t) {
  const dirs = [join(t, 'runner', 'ts'), join(t, 'devboard', 'hooks', 'reader'), join(t, 'devboard', 'hooks')]
  const files = dirs.flatMap((d) => {
    try {
      return readdirSync(d).filter((n) => /\.(ts|mjs)$/.test(n)).map((n) => join(d, n))
    } catch {
      return []
    }
  })
  return files.sort().map((p) => `${p}:${mtime(p)}`).join(' ')
}

// The WatchWorld of runner/ts/watchdog.ts
export function watchWorld(given) {
  const f = noRunner(given)
  const loop = loopWorld(f)
  const waits = waitsWorld(f)
  return {
    ...controlWorld(f),
    ...flowWorld(f),
    stopped: loop.stopped,
    lines: () => splitLines(readText(f.log)),
    seconds: () => Math.floor(Date.now() / 1000),
    nap: loop.nap,
    // the doctor's lines are the watchdog's, no lane's; a lock its push holds says "a doctor"
    session: sessionIn({ ...f, tag: 'watchdog: ', who: 'a doctor' }, f.repo),
    table: () => psLines(out(PS[0], PS.slice(1))),
    panes: (name) => out('tmux', ['list-panes', '-t', name, '-F', '#{pane_pid}']).split(/\s+/).filter(Boolean),
    held: () => waits.paused() || !!waits.red(),
    macWaits: waits.macWaits,                       // the ticket sessions that wait for the Mac (macworld.mjs)
    steps: (answer) => readText(answer + '.live'),
    mtime,
    asleep: clocksSlept,
    claudeAt: claudeWrite,
    dark: darkWake,
    code: () => codeStamp(f.t),
    again: () => {                                  // its pane's process ended and the watchdog started in it afresh
      spawnSync('tmux', ['respawn-pane', '-k', '-t', WATCHDOG, watchdogCommand(f.t)], { stdio: 'ignore' })
    },
  }
}
