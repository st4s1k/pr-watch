// The runners' own claude -p sessions (each next to its live, which names it; "lane": bugs for the bug runner's,
// tools for the tools runner's, errors for the errors loop's triage), with their cost, what they run on and their
// last steps (the board's Watch); and the other Claude Code sessions in pr-watch's development folders (the rest, the
// installed PR Watch's reviews among them, apart: the maintainer, 2026-10-06: "why do we track PR Watch (the app)
// sessions? it is not related to the development pipeline", then 2026-10-15 "expand that and see all session"). Those
// come from Claude Code's own session records, each while its process runs: `claude agents --json` is off where its
// disableAgentView setting is on, and the board listed none (2026-10-15: "also 0 busy").
import type { OtherSession, RunnerSession } from '../model.ts'
import { asRecord, readJson, splitLines, str, type Io } from './io.ts'
import { cost, type Costs } from './cost.ts'
import { firstAsk } from './firstask.ts'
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

// A session's folder is pr-watch's development: the clone (its dev/ too), or a work folder (pr-watch-work/<name>)
export async function related(io: Io, f: Pick<Files, 'repo' | 'ws'>, cwd: string) {
  const inside = (path: string) => [f.repo, f.ws].some((top) => path === top || path.startsWith(top + '/'))
  return inside(cwd) || inside(await io.real(cwd || '/'))
}

export type Trees = { bugs: Set<string>; testfix: Set<string>; tools: Set<string>; rust: Set<string> }

// Claude Code's session records (<config>/sessions/<pid>.json) of live sessions, the agreed live rule: a claude
// process runs by that pid and started no later than the record, which says when (a crashed session leaves its
// record, and its pid may go to another program, a later claude too); runner/ts/endsession.ts holds to the same
const SLACK_MS = 60000              // the process starts a little before it writes its record

async function liveRecords(io: Io, dir: string, table: Proc[]) {
  const now = io.now.getTime()
  const started = new Map(table.filter((p) => /(^|\/)claude( |$)/.test(p.command)).map((p) => [p.pid, now - p.secs * 1000]))
  const live: Record<string, unknown>[] = []
  for (const e of await io.list(dir)) {
    if (e.kind !== 'file' || !e.name.endsWith('.json')) continue
    const r = asRecord(await readJson(io, dir + '/' + e.name))
    const at = started.get(String(r.pid ?? ''))
    if (at !== undefined && typeof r.startedAt === 'number' && at <= r.startedAt + SLACK_MS) live.push(r)
  }
  return live
}

// One session as the card shows it: a name Claude Code made up (nameSource "derived", like pr-watch-e0) gives way to
// the first words of its first request
async function shown(io: Io, config: string, a: Record<string, unknown>): Promise<OtherSession> {
  const now = io.now.getTime()
  const byHand = str(a.nameSource) === 'user'
  const asked = str(a.nameSource) === 'derived' || !str(a.name) ? await firstAsk(io, config, str(a.cwd), str(a.sessionId)) : ''
  return { name: asked || str(a.name), folder: str(a.cwd).replaceAll(io.home, '~'), kind: str(a.kind),
    state: str(a.status) || str(a.state), pid: String(a.pid ?? ''), sid: str(a.sessionId), byHand,
    minutes: Math.floor((now - (typeof a.startedAt === 'number' ? a.startedAt : now)) / 60000) }
}

// The runners' sessions; with <others>, the other sessions in the development folders and how many elsewhere
export async function sessions(io: Io, f: Files, table: Proc[], trees: Trees, costs: Costs, others: boolean) {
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
  if (!others) return { own, other: [] as OtherSession[], elsewhere: 0, away: [] as OtherSession[] }
  const mine = new Set(own.map((s) => s.pid))
  const config = (await io.env('CLAUDE_CONFIG_DIR')) || io.home + '/.claude'
  const rest = (await liveRecords(io, config + '/sessions', table)).filter((a) => !mine.has(String(a.pid ?? '')))
  const other: OtherSession[] = []
  const away: OtherSession[] = []
  for (const a of rest) ((await related(io, f, str(a.cwd))) ? other : away).push(await shown(io, config, a))
  return { own, other, elsewhere: away.length, away }
}
