// Park and Unpark on the board (the maintainer, 2026-10-24: "parked (with un park on hover, and park on hover from queue
// somehow)"): a click on [ Park ] in a queue row or [ Unpark ] in a Parked row. The row moves at once (afterPark,
// afterUnpark: pure), then run-queue.sh does it: a tools item through queuedir (its file to dev/queue/parked/tools/ and
// back), the others through `park - "parked by you" <title>` (nothing built; the runner's own park) and `unpark`. A
// park waits for the ship lock, so the call may take a release: 120 s. A press that fails says so in a toast and the next
// read shows how things stand (changedByPress drops a read begun before the press).
import type { EngineInterface } from 'claude-code'
import { LANES } from './lanes.ts'
import { LISTS, type ParkKey, type QueueKey } from './lists.ts'
import type { BoardData, QueueItem } from './model.ts'
import { mdhm } from './reader/clock.ts'
import { laneBy } from './reader/lanetable.ts'
import type { ParkedRow } from './reader/lanepark.ts'
import { plain } from './reader/text.ts'
import { board, changedByPress, paths, view } from './state.ts'

const BY_YOU = 'parked by you'
const WAIT_MS = 120000

// The queue without the item titled <title>
const left = (title: string) => <Q extends { next: QueueItem[]; count: number }>(q: Q): Q => {
  const next = q.next.filter((i) => plain(i.title) !== plain(title))
  return { ...q, next, count: next.length }
}

// The board as it stands once <title> left queue <list> for Parked, at the top of it, "parked by you" (no file yet: it
// cannot be put back before the next read)
export function afterPark(d: BoardData, list: QueueKey, title: string, now: Date): BoardData {
  const out = left(title)
  const row: ParkedRow = { title: plain(title), day: mdhm(now), why: BY_YOU }
  const queues: Partial<BoardData> = list === 'queue' ? (d.queue ? { queue: out(d.queue) } : {})
    : list === 'bugs' ? (d.bugs?.queue ? { bugs: { ...d.bugs, queue: out(d.bugs.queue) } } : {})
    : list === 'testfix' ? (d.testfix?.queue ? { testfix: { ...d.testfix, queue: out(d.testfix.queue) } } : {})
    : (d.tools ? { tools: { ...d.tools, queue: out(d.tools.queue) } } : {})
  return { ...d, ...queues, parked: { ...d.parked, [list]: [row, ...(d.parked?.[list] ?? [])] } }
}

// The lane a Parked list is of
const laneOf = (list: ParkKey) => LANES.find((l) => l.parked.list === list)!.parked.lane

// The board as it stands once the row titled <title> left Parked list <list>
export function afterUnpark(d: BoardData, list: ParkKey, title: string): BoardData {
  const lane = laneOf(list)
  return { ...d, parked: { ...d.parked, [lane]: (d.parked?.[lane] ?? []).filter((r) => plain(r.title) !== plain(title)) } }
}

// A failure as a toast says it: the last line of its words (the log lines before it are the wait), cut on a character
export function failureLine(message: string, max = 140): string {
  const lines = message.split('\n').map((l) => l.trim()).filter(Boolean)
  const chars = Array.from(lines[lines.length - 1] ?? '')
  return chars.length > max ? chars.slice(0, max - 1).join('') + '…' : chars.join('')
}

// run-queue.sh <args> in the tools' folder; the failure's words, or '' when it went
async function tryQueue($: EngineInterface, args: string[]): Promise<string> {
  try {
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, ...args], { cwd: board.tools, timeoutMs: WAIT_MS })
    return r.exitCode === 0 ? '' : r.stderr.trim() || r.stdout.trim() || 'exit ' + r.exitCode
  } catch (err) {
    return err instanceof Error ? err.message : String(err)
  }
}

// run-queue.sh <args>; a toast when it fails
export async function runQueue($: EngineInterface, what: string, args: string[]) {
  const failed = await tryQueue($, args)
  if (failed) $.ui.toast('Could not ' + what + ': ' + failureLine(failed))
}

// The queue folder a Queue list is in
const queueLane = (list: QueueKey) => laneBy('state', list)?.folder ?? list

// A click on [ Park ] of queue <list>'s row titled <title>. A row that is still a file in an inbox goes to Parked by
// queuedir (no runner needed); else the runner's own park
export async function parkHere($: EngineInterface, list: QueueKey, title: string) {
  if (board.data) board.data = afterPark(board.data, list, title, new Date(await $.clock.now()))
  view.hovers = { ...view.hovers, [list]: undefined }
  changedByPress()
  $.ui.invalidate('ui.render')
  if (list === 'tools') return runQueue($, 'park it', ['queuedir', 'park', 'tools', title, BY_YOU])
  if (!(await tryQueue($, ['queuedir', 'parkinbox', title, BY_YOU]))) return
  await runQueue($, 'park it', ['park', '-', BY_YOU, title, queueLane(list)])
}

// A click on [ Unpark ] of Parked list <list>'s row titled <title>: its text kept where the row says
export async function unparkHere($: EngineInterface, list: ParkKey, title: string) {
  const row = LISTS[list].items(board.data).find((r) => plain(r.title) === plain(title))
  if (!row?.file) return
  if (board.data) board.data = afterUnpark(board.data, list, title)
  view.hovers = { ...view.hovers, [list]: undefined }
  changedByPress()
  $.ui.invalidate('ui.render')
  const lane = laneOf(list)
  await runQueue($, 'put it back', ['unpark', queueLane(lane as QueueKey), title, ...(lane === 'tools' ? [] : [row.file])])
}
