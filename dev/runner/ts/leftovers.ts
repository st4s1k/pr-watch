// The processes a session left behind (the maintainer's item doctor-session-leftovers, 2026-11-02: a cargo test ran
// 1 h 53 min after its build session ended). Pure: leftover() picks them from a list of processes.
export type Proc = { pid: number; ppid: number; command: string; cwd: string }

// The pids to end: no parent left (launchd is 1) and its folder or its program under <dir>; never <self>
export function leftover(procs: Proc[], dir: string, self: number): number[] {
  const under = `${dir.replace(/\/+$/, '')}/`
  return procs.filter((p) => p.pid > 1 && p.pid !== self && p.ppid === 1 &&
    (`${p.cwd}/`.startsWith(under) || p.command.includes(under))).map((p) => p.pid)
}

// The queue.log line for what was ended ('' when none)
export function endedLine(count: number, what: string): string {
  return count ? `  ended ${count} leftover process${count === 1 ? '' : 'es'} of the ${what}` : ''
}
