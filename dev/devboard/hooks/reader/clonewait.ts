// Why the clone (the live folder the runners run from) cannot take main: state/live-wait.json {why, behind, since},
// written by the tools runner (runner/ts/livewait.mjs) at each pass and removed once the clone has main
import type { CloneWait } from '../model.ts'
import { hm } from './clock.ts'
import { asRecord, readJson, str, type Io } from './io.ts'

// null when the file is missing, or has no reason
export async function cloneWait(io: Io, file: string): Promise<CloneWait | null> {
  const row = asRecord(await readJson(io, file))
  const why = str(row.why)
  const since = new Date(str(row.since))
  if (!why) return null
  return { why, behind: Number(row.behind) || 0, since: Number.isNaN(since.getTime()) ? '' : hm(since) }
}
