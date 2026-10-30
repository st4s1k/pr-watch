// The one-time move of the hold files to state/holds.json (the maintainer, 2026-10-27: "one writer keeps it all"): PAUSED,
// PAUSED-<lane>, STOP, STOP-<lane> and .off-<tmux> are read into the holds, PAUSE-AT-<lane> becomes the lane's own
// "pause here" mark; then the old files go. Run by start while everything is down, after the lane ids (laneids.mjs),
// so the files carry the ids. Run again, it finds nothing to move.
import { existsSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { HOLD_NAMES, HOLDS, holdsRead, STOPPED } from '../../devboard/hooks/reader/holds.ts'
import { LANE_IDS, RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { setLaneMark } from './lanestate.mjs'
import { update } from './records.mjs'

const OLD = HOLD_NAMES.filter((n) => ![HOLDS, STOPPED, LANE_IDS].includes(n))   // the files of before

const maybe = (path) => {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return null
  }
}

// The old hold files of the tools root <t> in holds.json and the lane marks; how many files moved
export function moveHolds(t) {
  const s = join(t, 'state')
  const files = OLD.filter((n) => existsSync(join(s, n)))
  const marks = RUNNERS.filter((r) => existsSync(join(s, `PAUSE-AT-${r.state}`)))
  if (!files.length && !marks.length) return 0
  if (files.length) {
    const { holds } = holdsRead((name) => maybe(join(s, name)))   // holds.json and the old files, merged
    update(join(s, HOLDS), {}, (record) => Object.assign(record, holds))
    for (const name of files) rmSync(join(s, name), { force: true })
  }
  for (const r of marks) {
    const at = join(s, `PAUSE-AT-${r.state}`)
    const title = (maybe(at) ?? '').trim()
    if (title) setLaneMark(s, r.state, 'pause-here', title)
    rmSync(at, { force: true })
  }
  return files.length + marks.length
}
