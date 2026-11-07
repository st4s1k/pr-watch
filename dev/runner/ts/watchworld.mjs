// The watchdog's world (runner/ts/watchdog.ts), read and written for real: the switches' world (controlworld.mjs),
// state/STOPPED, queue.log's lines, the clock, a nap that Stop ends, the doctor session in ../pr-watch, the processes
// (ps) and the tmux panes, the waits (Pause, the health check), the Mac's sleep and dark wake, its own code's stamp and
// its restart in its own tmux pane, the flow look's reads and its message to pr-watch-dev (flowworld.mjs), the parked
// items' facts and their move back (queuedir.mjs).
import { spawnSync } from 'node:child_process'
import { readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { PS, psLines } from '../../devboard/hooks/reader/procs.ts'
import { programOf } from './boardread.mjs'
import { codeStamp, mtime } from './codestamp.mjs'
import { WATCHDOG, watchdogCommand } from './control.ts'
import { controlWorld } from './controlworld.mjs'
import { flowWorld } from './flowworld.mjs'
import { laneMark, setLaneMark } from './lanestate.mjs'
import { pastLines } from './logrotateworld.mjs'
import { parkFacts, sortParked, unparkAll } from './queuedir.mjs'
import { SORT } from './parksort.ts'
import { releaseClock } from './releasetime.mjs'
import { sessionIn } from './sessionworld.mjs'
import { loopWorld, waitsWorld } from './waitsworld.mjs'
import { ageOf, clocksSlept, darkWake, noRunner, readText } from './world.mjs'

const out = (cmd, args) => spawnSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).stdout ?? ''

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

// <fn> run with the queue.log line saying <who> made the move (only for this call)
function by(who, fn) {
  const was = process.env.QUEUE_BY
  process.env.QUEUE_BY = who
  try {
    return fn()
  } finally {
    if (was === undefined) delete process.env.QUEUE_BY
    else process.env.QUEUE_BY = was
  }
}

// The WatchWorld of runner/ts/watchdog.ts
export function watchWorld(given) {
  const f = noRunner(given)
  const loop = loopWorld(f)
  const waits = waitsWorld(f)
  return {
    ...controlWorld(f),
    ...flowWorld(f),
    ...releaseClock(f.repo),
    groomTick: () => spawnSync(programOf(f.t), ['run', 'groom-check', 'tick'],
      { encoding: 'utf8', env: { ...process.env, PR_WATCH_TOOLS: f.t, PR_WATCH_REPO: f.repo } }).stdout ?? '',   // not built: ''
    sweptAgo: () => ageOf(join(f.s, '.docswept')),
    parkFacts,
    sortParked: () => by('the watchdog', () => sortParked(SORT)),
    unparkAll: (back) => by('the watchdog', () => unparkAll(back)),
    laneMark: (key, kind) => laneMark(f.s, key, kind),
    setLaneMark: (key, kind, text) => setLaneMark(f.s, key, kind, text),
    stopped: loop.stopped,
    lines: () => pastLines(f.log),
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
