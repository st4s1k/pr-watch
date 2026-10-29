// The one-time move of the state files to the lane ids (the lanes table, part 2; the maintainer, 2026-10-27, "queue the
// lanes table"): PAUSED-<x>, lane-<x>.json, vip-<x>.json, the plan files, and the keys of queue-turns.json and
// sessions.json take the lane's id (devboard/hooks/reader/lanetable.ts). Run by start while everything is down. It ends by
// writing state/.lane-ids: from then on the files are read and written under the ids, before it under the old names.
import { existsSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { LANE_IDS, LANE_ROWS } from '../../devboard/hooks/reader/lanetable.ts'
import { update, withLock } from './records.mjs'
import { rekey } from './settingwrite.mjs'

// The rows whose names change. The tests job's first: its old name is the tests runner's new id, so the two never meet
const RENAMED = LANE_ROWS.filter((r) => r.state !== r.id)
  .sort((a, b) => Number(LANE_ROWS.some((o) => o.id === b.state)) - Number(LANE_ROWS.some((o) => o.id === a.state)))

// <from> in <s> given the name <to>; true when it moved. <to> already there (only new code wrote it): <from> is dropped
function move(s, from, to) {
  if (!existsSync(join(s, from))) return false
  if (existsSync(join(s, to))) rmSync(join(s, from), { force: true })
  else renameSync(join(s, from), join(s, to))
  return true
}

// The record of <file> with each old key given its id (the id's value kept when there); how many keys moved
function rekeyed(file) {
  let n = 0
  if (existsSync(file)) {
    update(file, {}, (record) => {
      if (!record || typeof record !== 'object') return
      for (const r of RENAMED.filter((x) => x.kind === 'runner')) {   // the tests job has no key here
        if (!(r.state in record)) continue
        record[r.id] ??= record[r.state]
        delete record[r.state]
        n++
      }
    })
  }
  return n
}

// The state files of the tools root <t> given the lane ids; how many files and keys moved (0: nothing to move, or done)
export function moveLaneIds(t) {
  const s = join(t, 'state')
  if (!existsSync(s) || existsSync(join(s, LANE_IDS))) return 0
  return withLock(join(s, `${LANE_IDS}.lock.d`), () => (existsSync(join(s, LANE_IDS)) ? 0 : moveAll(t, s)))   // two starts at once: one moves
}

function moveAll(t, s) {
  let moved = 0
  for (const r of RENAMED) {
    for (const [from, to] of [[`PAUSED-${r.state}`, `PAUSED-${r.id}`], [`lane-${r.state}.json`, `lane-${r.id}.json`],
      [`vip-${r.state}.json`, `vip-${r.id}.json`]]) moved += Number(move(s, from, to))
  }
  const plans = join(s, 'plans')
  if (existsSync(plans)) {
    for (const r of RENAMED.filter((x) => x.kind === 'runner')) {
      for (const name of readdirSync(plans).filter((n) => n.startsWith(`${r.session}-`))) {
        moved += Number(move(plans, name, `${r.id}-${name.slice(r.session.length + 1)}`))
      }
    }
  }
  moved += rekeyed(join(s, 'queue-turns.json'))
  const sessions = join(s, 'sessions.json')
  if (existsSync(sessions)) {
    const before = readFileSync(sessions, 'utf8')
    rekey(t)
    moved += Number(readFileSync(sessions, 'utf8') !== before)
  }
  writeFileSync(join(s, LANE_IDS), isoSeconds(new Date()) + '\n')
  return moved
}
