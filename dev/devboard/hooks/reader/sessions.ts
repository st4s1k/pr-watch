// The runners' own claude -p and agy -p sessions (each next to its live, which names it; "lane": bugs for the bug runner's,
// tools for the tools runner's, errors for the errors loop's triage), with their cost, what they run on and their
// last steps (the board's Watch, the flights and the runner's gate read them until parts 14 and 15 of the read in Rust).
// The Sessions card's own rows, yours and the others on this Mac, and Clean up are made by the board window itself
// (board-window/src/reader/sessions.rs, claudes.rs): the read in Rust, part 4.
import type { RunnerSession } from '../model.ts'
import { splitLines, type Io } from './io.ts'
import { cost, type Costs } from './cost.ts'
import type { Files } from './paths.ts'
import { labels, type Proc } from './procs.ts'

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

// A runner session's last steps, as live writes them beside its answer (<answer>.live), else live.log's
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

export type Trees = { bugs: Set<string>; testfix: Set<string>; tools: Set<string>; rust: Set<string> }

// The runners' sessions
export async function sessions(io: Io, f: Files, table: Proc[], trees: Trees, costs: Costs) {
  const named = labels(table)
  const lane = (pid: string, label: string) => (trees.bugs.has(pid) ? 'bugs' : trees.testfix.has(pid) ? 'testfix'
    : trees.tools.has(pid) ? 'tools' : trees.rust.has(pid) ? 'rust' : label === 'triage' ? 'errors' : '')
  const byPid = await answers(io, f.answers)
  const own: RunnerSession[] = []
  for (const p of table) {
    const label = named.get(p.ppid)
    if (!(p.command.startsWith('claude -p ') || p.command.startsWith('agy -p ')) || label === undefined) continue
    const answer = byPid.get(p.pid)
    own.push({ label, pid: p.pid, minutes: Math.floor(p.secs / 60), cost: await cost(io, p.pid, costs), lane: lane(p.pid, label),
      steps: await steps(io, f, answer), how: await how(io, answer) })
  }
  return { own }
}
