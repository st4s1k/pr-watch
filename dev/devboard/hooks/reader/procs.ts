// The processes: ps once a read, the ones whose command matches, the folder one works in (lsof), and the processes a
// runner started (its tmux session and everything under it).
import { secs } from './clock.ts'
import { out, type Io } from './io.ts'

export type Proc = { pid: string; ppid: string; secs: number; command: string }
export type Found = { secs: number; command: string; pid: string }

export const PS = ['/bin/ps', '-ax', '-o', 'pid=,ppid=,etime=,command=']

// ps's lines as processes: its pid, its parent, how long it runs, its command (the watchdog reads ps so too)
export function psLines(text: string): Proc[] {
  const found: Proc[] = []
  for (const line of text.split('\n')) {
    const m = /^\s*(\S+)\s+(\S+)\s+(\S+)\s+(.*)$/.exec(line)
    if (m) found.push({ pid: m[1]!, ppid: m[2]!, secs: secs(m[3]!), command: m[4]! })
  }
  return found
}

// Every process
export const ps = async (io: Io): Promise<Proc[]> => psLines(await out(io, ...PS))

// The processes whose command matches
export const procs = (table: Proc[], pattern: RegExp): Found[] =>
  table.filter((p) => pattern.test(p.command)).map((p) => ({ secs: p.secs, command: p.command, pid: p.pid }))

// The folder a process works in (lsof), null when not known
export async function cwd(io: Io, pid: string) {
  const line = (await out(io, 'lsof', '-a', '-p', pid, '-d', 'cwd', '-Fn')).split('\n').find((l) => l.startsWith('n'))
  return line ? io.real(line.slice(1)) : null
}

// Of <found>, the ones working in that folder (the tests job's suite runs in ../pr-watch-work/test; a build session's own
// test runs in ../pr-watch-work/dev are not it)
export async function inFolder(io: Io, found: Found[], where: string) {
  const real = await io.real(where)
  const kept: Found[] = []
  for (const p of found) if ((await cwd(io, p.pid)) === real) kept.push(p)
  return kept
}

// The processes a runner started: its tmux session's panes and all under them
export async function treeOf(io: Io, table: Proc[], session: string): Promise<Set<string>> {
  return under(table, (await out(io, 'tmux', 'list-panes', '-t', session, '-F', '#{pane_pid}')).split(/\s+/).filter(Boolean))
}

// <roots> and every process under them
export function under(table: Proc[], roots: string[]): Set<string> {
  const children = new Map<string, string[]>()
  for (const p of table) children.set(p.ppid, [...(children.get(p.ppid) || []), p.pid])
  const found = new Set<string>()
  const todo = [...roots]
  while (todo.length) {
    const pid = todo.pop()!
    if (found.has(pid)) continue
    found.add(pid)
    todo.push(...(children.get(pid) || []))
  }
  return found
}

// Whether <pid> runs under the tests job (run-queue.sh tests), not under an item's own check
export function underJob(pid: string, table: Proc[]) {
  const parent = new Map(table.map((p) => [p.pid, p] as const))
  let at: string | undefined = pid
  for (let i = 0; i < 10; i++) {
    at = parent.get(at!)?.ppid
    if (at === undefined || at === '0' || at === '1') return false
    if (/run-queue\.sh tests/.test(parent.get(at)?.command || '')) return true
  }
  return false
}

const LIVE = /cli\.mjs live (\S+) (\S+)$/           // node cli.mjs live <answer file> <label>, beside each runner session

// Each runner session's label (build, fix, doctor, triage), by the pid of its parent: live beside claude names it
export function labels(table: Proc[]) {
  const named = new Map<string, string>()
  for (const p of table) {
    const m = LIVE.exec(p.command)
    if (m) named.set(p.ppid, m[2]!)
  }
  return named
}

// The runner sessions among <pids>: each one's answer file (its steps beside it, in <answer>.live) and its label
export function sessionsIn(table: Proc[], pids: Set<string>) {
  const found: { answer: string; label: string }[] = []
  for (const p of table) {
    const m = pids.has(p.pid) ? LIVE.exec(p.command) : null
    if (m) found.push({ answer: m[1]!, label: m[2]! })
  }
  return found
}

// A ship that runs (node cli.mjs ship <sha>, beside the next build) among <pids>: its commit, how long it runs, its pid
export function shipRun(table: Proc[], pids: Set<string>): { sha: string; secs: number; pid: string } | null {
  for (const p of table) {
    const m = /cli\.mjs ship ([0-9a-f]{7,40})\b/.exec(p.command)
    if (m && pids.has(p.pid)) return { sha: m[1]!, secs: p.secs, pid: p.pid }
  }
  return null
}
