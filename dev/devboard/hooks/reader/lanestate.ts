// A lane's marks, all in one file, state/lane-<lane>.json (the maintainer, 2026-10-27, "Queue in tools, all three
// parts": one state file per lane): {"seen": …, "tries": …, "shipped": …, "doneSeen": …, "pause-here": …}, each value the text of the
// small file it replaces. The runner (runner/ts/lanestate.mjs) writes them; the board reads. Pure.
import { idOf, laneBy } from './lanetable.ts'

export type Kind = 'seen' | 'tries' | 'shipped' | 'doneSeen' | 'pause-here'   // pause-here: the item title its runner waits before
export const KINDS: Kind[] = ['seen', 'tries', 'shipped', 'doneSeen', 'pause-here']

// The lane a key names: its state name, or its id once the ids are taken (moved; lanetable.ts: the watchdog's key is a
// session, the runner's own an env name)
export const laneName = (key: string, moved = true) => {
  const state = (laneBy('session', key) ?? laneBy('env', key))?.state ?? key
  return moved ? idOf(state) : state
}

// The file in state/ that holds that lane's marks
export const laneFile = (key: string, moved = true) => `lane-${laneName(key, moved)}.json`

// The mark of that kind in a lane file's text: '' when there is none, or the file is no JSON
export function markIn(text: string | null, kind: Kind): string {
  try {
    const mark = (JSON.parse(text ?? '') as Record<string, unknown> | null)?.[kind]
    return typeof mark === 'string' ? mark : ''
  } catch {
    return ''
  }
}

// Which lane and kind an old mark file (its name in state/) held; 'dead' for one nothing reads or writes any more
export function oldMark(name: string): { lane: string; kind: Kind } | 'dead' | null {
  if (name === '.watchdog-seen' || name.startsWith('.queue-base')) return 'dead'
  if (name === '.watchdog-tries') return { lane: 'queue', kind: 'tries' }
  if (name === '.shipped') return { lane: 'queue', kind: 'shipped' }
  if (name === '.tools-done-seen') return { lane: 'tools', kind: 'doneSeen' }
  const named = /^\.(watchdog-seen|watchdog-tries|shipped|done-seen)-(\w+)$/.exec(name)
  if (!named) return null
  const kind = ({ 'watchdog-seen': 'seen', 'watchdog-tries': 'tries', shipped: 'shipped', 'done-seen': 'doneSeen' } as const)[named[1]!
    ] as Kind
  return { lane: laneName(named[2]!, false), kind }   // its state name: the file is moved to the id later
}
