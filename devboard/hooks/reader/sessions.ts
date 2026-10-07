// The runners' own claude -p sessions (each next to its live.py, which names it; "lane": bugs for the bug runner's,
// tools for the tools runner's, errors for the errors loop's triage), with their cost, what they run on and their
// last steps (the board's Watch); and the other Claude Code sessions in pr-watch's development folders (claude agents
// --json; the rest, the installed PR Watch's reviews among them, only counted: the maintainer, 2026-10-06: "why do we
// track PR Watch (the app) sessions? it is not related to the development pipeline").
import type { OtherSession, RunnerSession } from '../model.ts'
import { asRecord, out, splitLines, str, type Io } from './io.ts'
import { cost, type Costs } from './cost.ts'
import type { Files } from './paths.ts'
import type { Proc } from './procs.ts'

const STEPS = 12

// The answer file of each running runner session, by its pid: run-queue.sh keeps the pid in <answer>.pid while it runs
async function answers(io: Io, folder: string) {
  const byPid = new Map<string, string>()
  for (const e of await io.list(folder)) {
    if (!e.name.endsWith('.pid') || e.name.startsWith('.')) continue
    const pid = ((await io.read(folder + '/' + e.name)) ?? '').trim()
    if (pid && !byPid.has(pid)) byPid.set(pid, folder + '/' + e.name.slice(0, -4))
  }
  return byPid
}

// A runner session's last steps, as live.py writes them beside its answer (<answer>.live), else live.log's
async function steps(io: Io, f: Files, answer: string | undefined) {
  if (!answer) return []
  const own = await io.read(answer + '.live')
  const text = own !== null ? own : (await io.run(['/usr/bin/tail', '-n', String(STEPS), f.live])).out
  return splitLines(text).slice(-STEPS)
}

// What a runner session runs on, as run-queue.sh wrote it beside its answer: "opus · xhigh · workflows off"
async function how(io: Io, answer: string | undefined) {
  return answer ? (splitLines((await io.read(answer + '.how')) ?? '')[0] ?? '').trim() : ''
}

// A session's folder is pr-watch's development: the repo, a worktree or tools folder next to it (pr-watch-*)
export async function related(io: Io, cwd: string) {
  const work = io.home + '/Workspace/'
  const path = cwd.startsWith(work) ? cwd : await io.real(cwd || '/')
  if (!path.startsWith(work)) return false
  const first = path.slice(work.length).split('/')[0]!
  return first === 'pr-watch' || first.startsWith('pr-watch-')
}

export type Trees = { bugs: Set<string>; tools: Set<string> }

// The runners' sessions; with <others>, the other sessions in the development folders and how many elsewhere
export async function sessions(io: Io, f: Files, table: Proc[], trees: Trees, costs: Costs, others: boolean) {
  const labels = new Map<string, string>()
  for (const p of table) {
    const m = /live\.py (\S+) (\S+)$/.exec(p.command)
    if (m) labels.set(p.ppid, m[2]!)
  }
  const lane = (pid: string, label: string) => (trees.bugs.has(pid) ? 'bugs' : trees.tools.has(pid) ? 'tools' : label === 'triage' ? 'errors' : '')
  const byPid = await answers(io, f.answers)
  const own: RunnerSession[] = []
  for (const p of table) {
    const label = labels.get(p.ppid)
    if (!p.command.startsWith('claude -p ') || label === undefined) continue
    const answer = byPid.get(p.pid)
    own.push({ label, pid: p.pid, minutes: Math.floor(p.secs / 60), cost: await cost(io, p.pid, costs), lane: lane(p.pid, label),
      steps: await steps(io, f, answer), how: await how(io, answer) })
  }
  if (!others) return { own, other: [] as OtherSession[], elsewhere: 0 }
  const mine = new Set(own.map((s) => s.pid))
  let agents: unknown[] = []
  try {
    const listed: unknown = JSON.parse((await out(io, 'claude', 'agents', '--json')) || '[]')
    agents = Array.isArray(listed) ? listed : []
  } catch {
    agents = []
  }
  const rest = agents.map(asRecord).filter((a) => !mine.has(String(a.pid ?? '')))
  const now = io.now.getTime()
  const other: OtherSession[] = []
  for (const a of rest) {
    if (!(await related(io, str(a.cwd)))) continue
    other.push({ name: str(a.name), folder: str(a.cwd).replaceAll(io.home, '~'), kind: str(a.kind), state: str(a.status) || str(a.state),
      pid: String(a.pid ?? ''), minutes: Math.floor((now - (typeof a.startedAt === 'number' ? a.startedAt : now)) / 60000) })
  }
  return { own, other, elsewhere: rest.length - other.length }
}
