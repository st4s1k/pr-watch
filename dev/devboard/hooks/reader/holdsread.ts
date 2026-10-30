// The holds as the board reads them: every hold file in state/ (holds.ts names them), then holds.ts's answer. The one
// place in the reader that opens them.
import type { Io } from './io.ts'
import { held, HOLD_NAMES, holdsFrom, STOPPED, type Held, type Holds } from './holds.ts'
import type { Files } from './paths.ts'
import type { LaneId } from './lanetable.ts'

export async function readHolds(io: Io, f: Files): Promise<{ holds: Holds; stopped: string }> {
  const texts: Record<string, string | null> = {}
  for (const name of HOLD_NAMES) texts[name] = await io.read(f.at(name))
  const stopped = texts[STOPPED] ?? null
  return { holds: holdsFrom(texts), stopped: stopped === null ? '' : stopped || '\n' }   // an empty file is a Stop too
}

// How that lane is held now; <own>: its own holds only (the board's Stop is shown beside, by its own part)
export async function heldOf(io: Io, f: Files, lane: LaneId, own = true): Promise<Held> {
  const { holds, stopped } = await readHolds(io, f)
  return held(holds, own ? '' : stopped, lane)
}
