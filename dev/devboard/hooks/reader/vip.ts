// A lane's VIP marks (state/vip-<lane>.json, runner/ts/vip.ts) on the board: the marked items sit first of the waiting
// ones, in the order marked, after the one being built, each tagged VIP. Pure but the read.
import type { QueueItem } from '../queuemodel.ts'
import { readJson, str, type Io } from './io.ts'
import { idOf, LANE_IDS, RUNNERS } from './lanetable.ts'
import type { Files } from './paths.ts'
import { plain } from './text.ts'

// The queue folder's lane (reader/queuefolder.ts) and the runner's name for it in the marks' file
export const VIP_LANE: Record<string, string> = Object.fromEntries(RUNNERS.map((r) => [r.folder, r.state]))

// The titles the lane's marks hold, in mark order ([] none)
export async function vipTitles(io: Io, f: Files, folder: string): Promise<string[]> {
  const moved = (await io.read(f.at(LANE_IDS))) !== null   // the lane files are named by the ids
  const lane = VIP_LANE[folder]!
  const list = await readJson(io, f.at(`vip-${moved ? idOf(lane) : lane}.json`))
  return Array.isArray(list) ? list.map((m) => str((m as { title?: unknown } | null)?.title)).filter(Boolean) : []
}

// <items> with the ones titled in <titles> moved up to the first places after the item being built, in the order of
// <titles>, each marked vip; a title not in the list changes nothing
export function withVips(items: QueueItem[], titles: string[]): QueueItem[] {
  const marked = titles.flatMap((t) => items.filter((i) => !i.building && plain(i.title) === plain(t)).slice(0, 1))
    .filter((i, k, all) => all.indexOf(i) === k)
  if (!marked.length) return items
  const building = items.filter((i) => i.building)
  const rest = items.filter((i) => !i.building && !marked.includes(i))
  return [...building, ...marked.map((i) => ({ ...i, vip: true as const })), ...rest]
}
