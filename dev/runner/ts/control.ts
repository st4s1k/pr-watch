// What node still keeps of the maintainer's switches: the one writer of the holds (setHold), for a runner's wait by a rule
// (waitsworld.mjs). The switches, the starts, the Stop, the runners' table and their tmux commands run in Rust:
// board-window/src/control/ (`prw-dev run <name>`), the watchdog too (board-window/src/watchdog/). setHold has a Rust twin
// (control/holds.rs), under the same lock: change both or neither. Pure: the files come in as a world (controlworld.mjs).
import { HOLDS, holdsRead, oldNames, type Kind, type Stop } from '../../devboard/hooks/reader/holds.ts'
import { LANE_IDS } from '../../devboard/hooks/reader/lanetable.ts'

type Writing = {
  there(name: string): boolean                      // state/<name> is there
  read(name: string): string                        // state/<name>, '' when none
  remove(name: string): void
  update(name: string, change: (record: Record<string, unknown>) => void): void   // state/<name>'s JSON changed in place, under a lock
}

// The holds as they read now (holds.json, and the old files still there; holds.ts), and the Stop's text
const holdsOf = (w: Writing) => holdsRead((name) => (w.there(name) ? w.read(name) : null))

// The one writer of the holds (state/holds.json, under a lock): <lane> is a lane id, ALL for the top Pause, WATCHDOG_KEY
// for the watchdog; <value> '' takes the hold away, and the old file that said it too
function setHold(w: Writing, kind: Kind, lane: string, value: string | Stop) {
  const old = oldNames(kind, lane, w.there(LANE_IDS))
  const now = holdsOf(w).holds[kind][lane]
  if (value === '' && now === undefined) return
  if (JSON.stringify(now) === JSON.stringify(value)) return    // nothing changes: no write
  if (value === '') for (const name of old) w.remove(name)
  w.update(HOLDS, (record) => {
    const part = (record[kind] ??= {}) as Record<string, unknown>
    if (value === '') delete part[lane]
    else part[lane] = value
  })
  if (value !== '') for (const name of old) w.remove(name)
}

// A runner's wait by a rule, with its words ('' ends it)
export const setWait = (w: Writing, lane: string, why: string) => setHold(w, 'waiting', lane, why)
