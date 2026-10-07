// The dev tools' own queue (work.md's "## Queue (in order)" at the tools root, never through PR Watch's queue; the
// maintainer, 2026-10-07: "so it's like a queue, let's add a card for it and an in flight at the bottom"), the item in
// flight (state/tools-flight.json, which whoever builds writes at each stage with runner/tools-flight.py: its item,
// size, kind, stage, since when, a note, the branch and who builds it) and the tools runner (tmux
// pr-watch-tools-runner). Items parked wait under work.md's "## Waiting for the maintainer". The four stages: Build,
// Check (tests and the type check), Merge (into the live folder), Live (the runners after their restart; the board
// reloads by itself). Build and Check run; Merge and Live are held while they wait.
import type { QueueItem, Stage, Stopped, Tools, ToolsFlight, ToolsRunner } from '../model.ts'
import { hm, iso } from './clock.ts'
import { asRecord, exists, out, readJson, str, type Io } from './io.ts'
import { paused, stopped, tagged, TOOLS } from './lanes.ts'
import type { Files } from './paths.ts'
import { procs, type Proc } from './procs.ts'
import { planned } from './building.ts'
import { listed, section } from './queue.ts'
import { plain } from './text.ts'

const STAGES: [string, string, number][] = [['build', 'Build', 6], ['check', 'Check', 2], ['merge', 'Merge', 1], ['live', 'Live', 1]]
const WAITS: Record<string, string> = { build: '', check: 'tests and the type check', merge: 'into the live folder', live: "after the runners' restart" }
const DONE: Record<string, string> = { build: 'built', check: 'passed', merge: 'merged', live: 'live' }

type Record_ = Record<string, unknown>

// The record whoever builds wrote, or null (no file, or not one)
async function readFlight(io: Io, f: Files): Promise<Record_ | null> {
  const r = await readJson(io, f.at('tools-flight.json'))
  return r && typeof r === 'object' && !Array.isArray(r) && str((r as Record_).item) ? (r as Record_) : null
}

// work.md as the build sees it: the branch it is built on (its own items already moved under Done), else the file
async function workText(io: Io, f: Files, branch = '') {
  if (branch) {
    const text = await out(io, 'git', '-C', io.tools, 'show', branch + ':work.md')
    if (text) return text
  }
  return (await io.read(f.workMd)) ?? ''
}

// The titles under work.md's "## Waiting for the maintainer": items the tools runner parked
export const waiting = (text: string) => [...section(text, 'Waiting for the maintainer').matchAll(/^- \*\*(.+?)\*\*/gm)].map((m) => plain(m[1]!))

// The queue's items, in order: the item in flight first and marked while it is built or checked; once it waits to
// merge or go live it is no queue item any more, wherever the file still lists it
export function toolsQueue(text: string, flight: Record_ | null): Tools['queue'] {
  let found = listed(section(text, 'Queue (in order)'))
  const item = str(flight?.item)
  if (item) found = found.filter((i) => plain(i.title) !== plain(item))
  const first = item && (flight!.stage === 'build' || flight!.stage === 'check')
    ? [{ title: plain(item), size: str(flight!.size), kind: str(flight!.kind) }] : []
  const all = [...first, ...found]
  return { next: all.map((i, n): QueueItem => ({ ...i, n: n + 1, building: first.length > 0 && n === 0 })), count: all.length }
}

// Minutes from start to end (now when none); null without a start
function minutes(now: Date, start: unknown, end?: unknown) {
  const began = iso(start)
  const ended = (end ? iso(end) : null) || now
  return began ? Math.max(0, Math.floor((ended.getTime() - began.getTime()) / 60000)) : null
}

// The four stages: done before the one it is in, that one running (Build, Check) or held (Merge, Live), waiting after
export function stages(now: Date, record: Record_): Stage[] {
  const at: Record_ = { ...asRecord(record.at) }
  const stage = str(record.stage) || 'build'
  if (!(stage in at)) at[stage] = str(record.since)
  const keys = STAGES.map(([k]) => k)
  const current = keys.includes(stage) ? keys.indexOf(stage) : keys.length
  return STAGES.map(([key, name, weight], i): Stage => {
    const took = minutes(now, at[key], i + 1 < keys.length ? at[keys[i + 1]!] : undefined)
    if (i < current) {
      const done = took !== null && (key === 'build' || key === 'check')
      return { name, state: 'done', value: done ? String(took) : '✓', unit: done ? 'min' : '', detail: DONE[key]!, weight }
    }
    if (i === current) {
      const running = key === 'build' || key === 'check'
      return { name, state: running ? 'running' : 'held', value: running ? String(took ?? 0) : '–', unit: running ? 'min' : '',
        detail: str(record.note) || WAITS[key] || 'being built', weight, fraction: running ? 0.5 : 0 }
    }
    return { name, state: 'waits', value: '–', unit: '', detail: WAITS[key] || '', weight }
  })
}

// The item in flight in the shape of the runners' (In flight's), with its stage, branch and note
export function toolsFlight(now: Date, record: Record_ | null): ToolsFlight | null {
  if (!record) return null
  const began = iso(record.since)
  return { item: plain(str(record.item)), size: str(record.size), kind: str(record.kind), commit: '', stages: stages(now, record), next: null,
    stage: str(record.stage) || 'build', since: began ? hm(began) + ' · ' + minutes(now, record.since) + ' min' : '',
    note: str(record.note), branch: str(record.branch), by: str(record.by) || 'runner' }
}

// The tools runner: building, waiting, paused, stopping, restarting, stopped (a stop with a reason, or gone with no
// word), off (never started, or stopped by STOP-tools), else running. <lines>: its own lines, "[tools] " taken off
async function runner(io: Io, f: Files, lines: string[], table: Proc[], record: Record_ | null): Promise<ToolsRunner> {
  const alive = procs(table, /tools-runner\.sh loop/).length > 0
  const last = lines[lines.length - 1] || ''
  const stopTools = await exists(io, f.stopTools)
  const restarting = (await planned(io, 'pr-watch-tools-runner')) && (!alive || stopTools)
  let began = -1
  lines.forEach((l, i) => { if (l.slice(17).startsWith('started:')) began = i })
  let stop: Stopped | null = null
  if (!(alive || restarting || !last)) {
    stop = (await stopped(io, lines.slice(began + 1)))
      || { item: '', why: 'it ended with no word of its own (last: ' + last.slice(17) + ')', said: '', time: last.slice(11, 16) }
  }
  if (stop?.why?.startsWith('stopped (STOP')) stop = null      // stop-tools: the maintainer's, no red
  const by = str(record?.by) || 'runner'
  let state: string
  if (restarting) state = 'restarting'
  else if (!alive) state = stop ? 'stopped' : 'off'
  else if (stopTools) state = 'stopping'
  else if (paused(lines)) state = 'paused'
  else if (record && by === 'runner' && ['build', 'check', 'merge'].includes(str(record.stage))) state = 'building'
  else state = (await exists(io, f.at('.tools-idle'))) ? 'waiting' : 'running'
  return { running: alive, state, last: last.slice(11), stopped: stop, item: state === 'building' ? plain(str(record?.item)) : '' }
}

// The dev board's Dev tools fold and its states line
export async function tools(io: Io, f: Files, log: string[], table: Proc[]): Promise<Tools> {
  const record = await readFlight(io, f)
  const text = await workText(io, f, str(record?.branch))
  return { queue: toolsQueue(text, record), flight: toolsFlight(io.now, record), waiting: waiting(await workText(io, f)),
    runner: await runner(io, f, tagged(log, TOOLS), table, record) }
}

const RUNNER_WORDS: Record<string, string> = { building: 'building', waiting: 'waiting for an item', paused: 'paused by the usage gate',
  stopping: 'stops after this item', restarting: 'restarts after this item', running: 'running', off: 'not running (run-queue.sh start starts it)' }

// The tools in one plain line, for /progress: the tools runner, the item in flight, what waits for you
export function toolsWords(t: Tools) {
  const r = t.runner
  const state = r?.state || ''
  const said = state === 'stopped' && r?.stopped ? 'stopped at ' + r.stopped.time + ': ' + r.stopped.why : RUNNER_WORDS[state] ?? state
  const parts = said ? ['Tools runner: ' + said] : []
  if (t.flight) {
    const at = t.flight.stages.find((x) => x.state === 'running' || x.state === 'held')
    parts.push(t.flight.item + (at ? ' (' + at.name.toLowerCase() + ': ' + at.detail + ')' : ' (live)'))
  }
  if (t.waiting?.length) parts.push(t.waiting.length + ' parked in work.md (Waiting for the maintainer)')
  return parts.length ? parts.join('; ') + '.' : ''
}
