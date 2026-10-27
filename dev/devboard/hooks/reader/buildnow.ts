// A lane's "build now" request (state/build-now-<lane>.json, runner/ts/buildnow.ts) on the board: its item is the first
// of the waiting ones, after the one being built, marked "next · by you". Pure but the read.
import type { QueueItem } from '../queuemodel.ts'
import { asRecord, readJson, str, type Io } from './io.ts'
import type { Files } from './paths.ts'
import { plain } from './text.ts'

// The queue folder's lane (reader/queuefolder.ts) and the runner's name for it in the request's file
export const NOW_LANE: Record<string, string> = { app: 'queue', bugs: 'bugs', tests: 'testfix', tools: 'tools' }

// The title the lane's request asks for, while its build has not started ('' none; one that started is the item being built)
export async function requested(io: Io, f: Files, folder: string): Promise<string> {
  const r = asRecord(await readJson(io, f.at('build-now-' + NOW_LANE[folder] + '.json')))
  return r.started ? '' : str(r.title)
}

// <items> with the one titled <title> moved up to the first place after the item being built, marked next by you; the
// one being built, or a title not in the list, changes nothing
export function withNext(items: QueueItem[], title: string): QueueItem[] {
  const at = title ? items.findIndex((i) => !i.building && plain(i.title) === plain(title)) : -1
  if (at < 0) return items
  const first = items[0]?.building ? 1 : 0
  const rest = items.filter((_, k) => k !== at)
  return [...rest.slice(0, first), { ...items[at]!, next: 'you' }, ...rest.slice(first)]
}
