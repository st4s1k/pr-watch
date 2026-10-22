// The dev tools' own queue (the item files of dev/queue/tools/, else work.md's "## Queue (in order)" at the tools root,
// never through PR Watch's queue; the maintainer, 2026-10-07: "so it's like a queue, let's add a card for it and an in
// flight at the bottom"), the item in flight (state/tools-flight.json, which whoever builds writes at each stage with run-queue.sh tools-flight: its item,
// size, kind, stage, since when, a note, the branch and who builds it) and the tools runner (tmux
// pr-watch-tools-runner). Items parked wait under work.md's "## Waiting for the maintainer". The four stages: Build,
// Check (tests and the type check), Merge (onto main, pushed), Live (the clone took it, the runners after their
// restart; the board reloads by itself), as ../stages.ts lists them. Build and Check run; Merge and Live are held while they wait.
import type { QueueItem, Stage, Stopped, Tools, ToolsFlight, ToolsRunner } from '../model.ts'
import { hm, iso } from './clock.ts'
import { asRecord, exists, out, readJson, str, type Io } from './io.ts'
import { holds, paused, stopped, tagged, TOOLS } from './lanes.ts'
import type { Files } from './paths.ts'
import { pauseFile } from './watchlanes.ts'
import { procs, type Proc } from './procs.ts'
import { planned } from './building.ts'
import { itemsIn } from './parked.ts'
import { listed } from './items.ts'
import { folderItems, type Found } from './queuefolder.ts'
import { section } from './queue.ts'
import { specsFound, withSpec } from './spec.ts'
import { BOLD, plain } from './text.ts'
import { TOOLS_STAGES, waiting as before } from '../stages.ts'
import { toolsDone } from './toolsdone.ts'

type Record_ = Record<string, unknown>

// The record whoever builds wrote, or null (no file, or not one)
async function readFlight(io: Io, f: Files): Promise<Record_ | null> {
  const r = await readJson(io, f.at('tools-flight.json'))
  return r && typeof r === 'object' && !Array.isArray(r) && str((r as Record_).item) ? (r as Record_) : null
}

// work.md in the live folder, or as a build's branch has it (that branch is cut when the build starts: items queued
// since are only in the live file); ./ is the tools root's own path in the repo (dev/)
async function workText(io: Io, f: Files, branch = '') {
  if (branch) {
    const text = await out(io, 'git', '-C', io.tools, 'show', branch + ':./work.md')
    if (text) return text
  }
  return (await io.read(f.workMd)) ?? ''
}

// The items under work.md's "## Waiting for the maintainer", the tools runner parked them: each with what it asks
const parkedTools = (text: string) => itemsIn(section(text, 'Waiting for the maintainer'))
const titles = (parked: { title: string }[]) => parked.map((p) => plain(p.title))
export const waiting = (text: string) => titles(parkedTools(text))

// The titles a build's branch moved under Done: no queue item any more, though the live file lists them till it merges
const DONE_LINE = new RegExp('^- ' + BOLD, 'gm')
export const doneOn = (text: string) => [...section(text, 'Done').matchAll(DONE_LINE)].map((m) => plain(m[1]!))

// The items of work.md's Queue section, each with the file's text (its own text, as a folder's item files have theirs)
export const inList = (text: string): Found[] => listed(section(text, 'Queue (in order)')).map((item) => ({ item, text }))

// The queue's items, in order (the maintainer, 2026-10-10: "tools queue shows only one item": the list was read from
// the build's branch, cut before four items were queued; so it is the live one's): the item in flight first and marked
// while it is built or checked; once it waits to merge or go live it is no queue item any more, wherever it is still
// listed; nor is one in `gone` (doneOn the build's branch). Each with its spec, in the tools' folder `root`
export function toolsQueue(items: Found[], flight: Record_ | null, gone: string[] = [], root = ''): Tools['queue'] {
  let found = items.filter((x) => !gone.includes(plain(x.item.title)))
  const item = str(flight?.item)
  const own = items.find((x) => plain(x.item.title) === plain(item))?.text ?? ''     // the item in flight's own text, for its spec
  if (item) found = found.filter((x) => plain(x.item.title) !== plain(item))
  const first = item && (flight!.stage === 'build' || flight!.stage === 'check')
    ? [{ item: { title: plain(item), size: str(flight!.size), kind: str(flight!.kind) }, text: own }] : []
  const all = [...first, ...found]
  return { next: all.map((x, n): QueueItem => withSpec(root, x.text, { ...x.item, n: n + 1, building: first.length > 0 && n === 0 })),
    count: all.length }
}

// Minutes from start to end (now when none); null without a start
function minutes(now: Date, start: unknown, end?: unknown) {
  const began = iso(start)
  const ended = (end ? iso(end) : null) || now
  return began ? Math.max(0, Math.floor((ended.getTime() - began.getTime()) / 60000)) : null
}

// A stage's minutes: its wall clock, less the time a pause held it before (record.held[stage], seconds, which Resume
// adds: runner/ts/control.ts); a stage paused now stops at the pause (the maintainer, 2026-10-17: "build is paused why
// does it show 1178 min building?")
function builtMinutes(now: Date, record: Record_, stage: string, start: unknown, end: unknown, pausedAt: Date | null | false) {
  const wall = minutes(pausedAt || now, start, end)
  const held = Number(asRecord(record.held)[stage]) || 0
  return wall === null ? null : Math.max(0, wall - Math.floor(held / 60))
}

// The stages (TOOLS_STAGES): done before the one it is in, that one running (its time in minutes: Build, Check) or
// held (no time: Merge, Live), waiting after
export function stages(now: Date, record: Record_, pausedAt: Date | null = null): Stage[] {
  const at: Record_ = { ...asRecord(record.at) }
  const stage = str(record.stage) || 'build'
  if (!(stage in at)) at[stage] = str(record.since)
  const keys = TOOLS_STAGES.map((s) => s.key)
  const current = keys.includes(stage) ? keys.indexOf(stage) : keys.length
  return TOOLS_STAGES.map((s, i): Stage => {
    const { name, weight } = s
    const took = builtMinutes(now, record, s.key, at[s.key], i + 1 < keys.length ? at[keys[i + 1]!] : undefined, i === current && pausedAt)
    const timed = s.time === 'minutes'
    if (i < current) {
      const done = took !== null && timed
      return { name, state: 'done', value: done ? String(took) : '✓', unit: done ? 'min' : '', detail: s.done, weight }
    }
    if (i === current) {
      return { name, state: timed ? 'running' : 'held', value: timed ? String(took ?? 0) : '–', unit: timed ? 'min' : '',
        detail: str(record.note) || s.waits || 'being built', weight, fraction: timed ? 0.5 : 0 }
    }
    return before(s)
  })
}

// The failed check a fix session is on (record.failed, which the runner writes with the fix session's start), in the
// stage Check only; none otherwise. The maintainer, 2026-10-21: "its check failed at 23:05 and a fix session has worked
// on it for over an hour, but the card only says checking since 22:49"
function failedCheck(now: Date, record: Record_, pausedAt: Date | null) {
  const failed = asRecord(record.failed)
  const at = iso(failed.at)
  if (str(record.stage) !== 'check' || !at) return {}
  return { failed: { what: str(failed.what) || 'check', time: hm(at), min: minutes(pausedAt || now, failed.at) ?? 0 } }
}

// The item in flight in the shape of the runners' (In flight's), with its stage, branch and note; none once it is done
// (live after the runners' restart: it shows under Done, toolsdone.ts; the maintainer, 2026-10-20, on one done at 00:43
// still in flight at 03:39, "live since 00:43 · 176 min"); held at Merge or Live, since when with no running counter
// (the maintainer, 2026-10-20)
export function toolsFlight(now: Date, record: Record_ | null, pausedAt: Date | null = null): ToolsFlight | null {
  if (!record || str(record.stage) === 'done') return null
  const began = iso(record.since)
  const stage = stages(now, record, pausedAt).find((x) => x.state === 'running')
  return { item: plain(str(record.item)), size: str(record.size), kind: str(record.kind), commit: '', stages: stages(now, record, pausedAt), next: null,
    ...failedCheck(now, record, pausedAt),
    ...(pausedAt && stage ? { built: Number(stage.value) || 0 } : {}),
    stage: str(record.stage) || 'build', since: !began ? '' : hm(began) + (!stage ? ''         // held (Merge, Live): no counter
      : ' · ' + builtMinutes(now, record, str(record.stage) || 'build', record.since, undefined, pausedAt) + ' min'),
    note: str(record.note), branch: str(record.branch), by: str(record.by) || 'runner', link: str(record.link) }
}

// The tools runner: building, waiting, paused, stopping, restarting, stopped (a stop with a reason, or gone with no
// word), off (never started, or stopped by STOP-tools), else running; paused by the gate, when its room comes. <lines>:
// its own lines, "[tools] " taken off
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
  const gate = paused(lines)                                    // the usage gate's pause, its room time from its note
  let state: string
  if (restarting) state = 'restarting'
  else if (!alive) state = stop ? 'stopped' : 'off'
  else if (stopTools) state = 'stopping'
  else if (gate) state = 'paused'
  else if (record && by === 'runner' && ['build', 'check', 'merge'].includes(str(record.stage))) state = 'building'
  else state = (await exists(io, f.at('.tools-idle'))) ? 'waiting' : 'running'
  return { running: alive, state, last: last.slice(11), stopped: stop, item: state === 'building' ? plain(str(record?.item)) : '',
    paused: gate, holds: holds(lines) }
}

// When the tools build was paused: the top line's Pause or its own (state/PAUSED, PAUSED-tools), the earlier; null when not
async function heldSince(io: Io, f: Files): Promise<Date | null> {
  const times = []
  for (const name of ['PAUSED', pauseFile('tools')]) {
    const at = iso(((await io.read(f.at(name))) ?? '').trim())
    if (at) times.push(at)
  }
  return times.length ? new Date(Math.min(...times.map((t) => t.getTime()))) : null
}

// The Live stage's words once the clone has the build though the record still says it waits (its note starts "waits:",
// the runner's own words once it writes one stay). The maintainer, 2026-10-19: "so this looks correct?"
const CLONE_WAIT = 'waits:'
export const NEXT_LOOK = "goes live at the runner's next look"
async function cloneHas(io: Io, record: Record_ | null) {
  if (str(record?.stage) !== 'live' || !str(record?.note).startsWith(CLONE_WAIT)) return false
  const ran = await io.run(['git', '-C', io.tools, 'merge-base', '--is-ancestor', 'origin/main', 'main'])
  return ran.code === 0
}

// The item in flight, its Live stage worded for a clone that took the build
async function flightOf(io: Io, record: Record_ | null, held: Date | null) {
  const flight = toolsFlight(io.now, record, held)
  if (!flight || !(await cloneHas(io, record))) return flight
  return { ...flight, note: 'waits for the runner', stages: stages(io.now, { ...record!, note: NEXT_LOOK }, held) }
}

// The dev board's Dev tools fold and its NOW card
export async function tools(io: Io, f: Files, log: string[], table: Proc[]): Promise<Tools> {
  const record = await readFlight(io, f)
  const live = await workText(io, f)
  const branch = str(record?.branch)
  const parked = parkedTools(live)
  const q = toolsQueue((await folderItems(io, f, 'tools')) ?? inList(live), record, branch ? doneOn(await workText(io, f, branch)) : [], io.tools)
  return { queue: { ...q, next: await specsFound(io, q.next) }, flight: await flightOf(io, record, await heldSince(io, f)), waiting: titles(parked),
    questions: parked, runner: await runner(io, f, tagged(log, TOOLS), table, record),
    ...(await toolsDone(io, f, str(record?.stage) === 'live' ? plain(str(record?.item)) : '')) }
}
