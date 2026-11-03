// Ends the processes a session left behind in its folder (runner/ts/leftovers.ts), read and ended for real.
import { spawnSync } from 'node:child_process'
import { realpathSync } from 'node:fs'
import { endedLine, leftover } from './leftovers.ts'

const out = (cmd, args) => spawnSync(cmd, args, { encoding: 'utf8', maxBuffer: 1 << 26 }).stdout ?? ''

// Every process: pid, parent, command, and its folder (lsof)
function processes() {
  const cwd = new Map()
  let pid = 0
  for (const line of out('/usr/sbin/lsof', ['-a', '-d', 'cwd', '-Fpn']).split('\n')) {
    if (line[0] === 'p') pid = Number(line.slice(1))
    else if (line[0] === 'n') cwd.set(pid, line.slice(1))
  }
  return out('/bin/ps', ['-axo', 'pid=,ppid=,command=']).split('\n').map((l) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(l))
    .filter(Boolean).map((m) => ({ pid: Number(m[1]), ppid: Number(m[2]), command: m[3], cwd: cwd.get(Number(m[1])) ?? '' }))
}

// Ends what is left of <what> in <dir> (SIGKILL: a cargo test ignores nothing worth keeping), says it once in queue.log.
// Never the live dev folder, where the runners themselves run (<live>).
export function endLeftovers(dir, what, say, live = '') {
  if (!dir || (live && (live === dir || live.startsWith(dir + '/') || dir.startsWith(live + '/')))) return
  let real = dir                                    // lsof says the real path (/private/var, not /var)
  try { real = realpathSync(dir) } catch { /* the folder is gone: nothing runs in it */ }
  const pids = leftover(processes(), real, process.pid)
  for (const pid of pids) {
    try { process.kill(pid, 'SIGKILL') } catch { /* gone already */ }
  }
  const line = endedLine(pids.length, what)
  if (line) say(line)
}
