// The ticket sessions' wait for the Mac (runner/ts/macwait.ts), read for real: PR Watch's own word, `pr-watch-ctl.sh
// mac-waits --json` (never its files or code: the board and the runners depend on PR Watch one way), and the tests
// job's run, which a wait stops: the run's process group gets TERM, then KILL after 10 s.
import { spawn, spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, mkdirSync, openSync } from 'node:fs'
import { dirname } from 'node:path'
import { POLL, waitsOf } from './macwait.ts'
import { exited, logLines, ownEnv } from './world.mjs'

export const CTL = '/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/pr-watch-ctl.sh'
const ASK_LIMIT = 10                                // seconds the mac-waits command has
const KILL_AFTER = 10                               // seconds a stopped run has to end before its group is killed

// The sessions that wait now; null when the command is missing (an older PR Watch) or does not answer
export function macWaits(ctl = CTL) {
  const ran = spawnSync(ctl, ['mac-waits', '--json'], { encoding: 'utf8', timeout: ASK_LIMIT * 1000,
    stdio: ['ignore', 'pipe', 'ignore'] })
  return ran.status === 0 ? waitsOf(ran.stdout) : null
}

const signal = (pid, how) => {                      // to the run's whole group; it may be gone already
  try {
    process.kill(-pid, how)
  } catch { /* ended */ }
}

const ENDS = ['SIGHUP', 'SIGTERM', 'SIGINT']        // how the job ends: its tmux session killed, the board's Stop

// PR Watch's tests/run.sh <tests> in <folder> into <log>, with <extra> in its environment, as runTests does; every
// <every> seconds <waits> is asked, and while it lists a session the run is stopped. The suite's lines, or { yielded:
// the sessions that waited } when a wait stopped it. The run has its own process group (to stop it whole), so when the
// job itself ends the run is stopped too: it never goes on alone, outside the watchdog's view
export async function runYielding(log, folder, tests, extra, waits, every = POLL) {
  mkdirSync(dirname(log), { recursive: true })
  const fd = openSync(log, 'w')
  const child = spawn('tests/run.sh', tests, { cwd: folder, env: ownEnv(extra), stdio: ['ignore', fd, fd], detached: true })
  closeSync(fd)
  const dies = (how) => {                           // the job's end: the run's group first, then the job as it would end
    signal(child.pid, 'SIGTERM')
    ENDS.forEach((s) => process.removeListener(s, dies))
    process.kill(process.pid, how)
  }
  ENDS.forEach((s) => process.on(s, dies))
  let yielded = null
  let kill = null
  const look = setInterval(() => {
    if (yielded || !child.pid) return
    const list = waits()
    if (!list.length) return
    yielded = list
    signal(child.pid, 'SIGTERM')
    kill = setTimeout(() => signal(child.pid, 'SIGKILL'), KILL_AFTER * 1000)
  }, every * 1000)
  const code = await exited(child)
  ENDS.forEach((s) => process.removeListener(s, dies))
  clearInterval(look)
  clearTimeout(kill)
  if (code === 127) appendFileSync(log, 'tests/run.sh: did not start\n')
  return yielded ? { yielded } : logLines(log)
}
