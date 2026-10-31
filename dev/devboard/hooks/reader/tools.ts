// The dev tools' own queue (the item files of dev/queue/tools/, never through PR Watch's queue; the maintainer,
// 2026-10-07: "so it's like a queue, let's add a card for it and an in flight at the bottom"), the item in flight
// (state/tools-flight.json, which whoever builds writes at each stage with run-queue.sh tools-flight) and the tools runner
// (tmux pr-watch-tools-runner). Only what /progress prints and the runner's gate reads is made here: the queue's count and
// titles (its item in flight first and marked while it is built or checked, out of it once it waits to merge or go live),
// the item in flight with its stage and note, and the runner's state. The dev board's window reads the queue, the four stages
// and the pause itself, in Rust (board-window/src/reader/tools.rs, queue.rs).
import type { QueueItem, Stopped, Tools, ToolsFlight, ToolsRunner } from '../model.ts'
import { readJson, exists, str, type Io } from './io.ts'
import { holds, paused, stopped, tagged, TOOLS } from './lanes.ts'
import type { Files } from './paths.ts'
import { heldOf } from './holdsread.ts'
import { procs, type Proc } from './procs.ts'
import { planned } from './building.ts'
import { folderItems, type Found } from './queuefolder.ts'
import { plain } from './text.ts'

type Record_ = Record<string, unknown>

// The record whoever builds wrote, or null (no file, or not one)
async function readFlight(io: Io, f: Files): Promise<Record_ | null> {
  const r = await readJson(io, f.at('tools-flight.json'))
  return r && typeof r === 'object' && !Array.isArray(r) && str((r as Record_).item) ? (r as Record_) : null
}

// The queue's items, in order (the maintainer, 2026-10-10: "tools queue shows only one item": the list was read from
// the build's branch, cut before four items were queued; so it is the live one's): the item in flight first and marked
// while it is built or checked; once it waits to merge or go live it is no queue item any more, wherever it is still listed
export function toolsQueue(items: Found[], flight: Record_ | null): Tools['queue'] {
  const item = str(flight?.item)
  const found = item ? items.filter((x) => plain(x.item.title) !== plain(item)) : items
  const first: Found[] = item && (flight!.stage === 'build' || flight!.stage === 'check')
    ? [{ item: { title: plain(item), size: str(flight!.size), kind: str(flight!.kind) }, text: '' }] : []
  const all = [...first, ...found]
  return { next: all.map((x, n): QueueItem => ({ ...x.item, n: n + 1, building: first.length > 0 && n === 0 })), count: all.length }
}

// The item in flight with its stage and its builder's note; none once it is done (live after the runners' restart: it shows
// under Done, board-window/src/reader/done.rs)
export function toolsFlight(record: Record_ | null): ToolsFlight | null {
  if (!record || str(record.stage) === 'done') return null
  return { item: plain(str(record.item)), stage: str(record.stage) || 'build', note: str(record.note) }
}

// The tools runner: building, waiting, paused, stopping, restarting, stopped (a stop with a reason, or gone with no
// word), off (never started, or stopped after its item), else running; paused by the gate, when its room comes. <lines>:
// its own lines, "[tools] " taken off
async function runner(io: Io, f: Files, lines: string[], table: Proc[], record: Record_ | null): Promise<ToolsRunner> {
  const alive = procs(table, /tools-runner\.sh loop/).length > 0
  const last = lines[lines.length - 1] || ''
  const stopTools = (await heldOf(io, f, 'tools')).held === 'stopped'
  const restarting = (await planned(io, 'pr-watch-tools-runner')) && (!alive || stopTools)
  let began = -1
  lines.forEach((l, i) => { if (l.slice(17).startsWith('started:')) began = i })
  let stop: Stopped | null = null
  if (!(alive || restarting || !last)) {
    stop = (await stopped(io, lines.slice(began + 1)))
      || { item: '', why: 'it ended with no word of its own (last: ' + last.slice(17) + ')', said: '', time: last.slice(11, 16) }
  }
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

// The dev board's Tools lane and its NOW card
export async function tools(io: Io, f: Files, log: string[], table: Proc[]): Promise<Tools> {
  const record = await readFlight(io, f)
  return { queue: toolsQueue(await folderItems(io, f, 'tools'), record), flight: toolsFlight(record),
    runner: await runner(io, f, tagged(log, TOOLS), table, record) }
}
