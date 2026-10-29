// A lane's marks read and written for real: state/lane-<lane>.json (devboard/hooks/reader/lanestate.ts names them), by
// records.mjs, so two writers at once keep both. The old small files (.watchdog-seen-*, .watchdog-tries-*, .shipped-*,
// .done-seen-*) are moved into them once (migrateLanes).
import { existsSync, readdirSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { laneFile, markIn, oldMark } from '../../devboard/hooks/reader/lanestate.ts'
import { LANE_IDS } from '../../devboard/hooks/reader/lanetable.ts'
import { load, update } from './records.mjs'

const fileOf = (s, key) => join(s, laneFile(key, existsSync(join(s, LANE_IDS))))   // the ids once moved

// The lane's mark of that kind ('' when none)
export function laneMark(s, key, kind) {
  try {
    return markIn(readFileSync(fileOf(s, key), 'utf8'), kind)
  } catch {
    return ''
  }
}

// That mark of the lane replaced by <text>
export const setLaneMark = (s, key, kind, text) => update(fileOf(s, key), {}, (marks) => { marks[kind] = text })

// That kind of mark gone from every lane (the watchdog forgets what it saw while it was off)
export function clearMarks(s, kind) {
  for (const name of readdirSync(s).filter((n) => /^lane-\w+\.json$/.test(n))) {
    if (kind in load(join(s, name), {})) update(join(s, name), {}, (marks) => { delete marks[kind] })
  }
}

// Each old mark file in state/ put into its lane file (over what is there: only an older code writes the old file, so
// it is the newer), then removed; the dead ones removed. How many were moved
export function migrateLanes(s) {
  let moved = 0
  if (!existsSync(s)) return moved
  for (const name of readdirSync(s)) {
    const old = oldMark(name)
    if (!old) continue
    if (old !== 'dead') {
      let text
      try {
        text = readFileSync(join(s, name), 'utf8')
      } catch {
        continue                                    // another process moved it first
      }
      setLaneMark(s, old.lane, old.kind, text)
      moved++
    }
    rmSync(join(s, name), { force: true })
  }
  return moved
}
