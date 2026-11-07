// The one-time move of the Rust lane's state to the Refactor lane's names (2026-11-08, DECISIONS "The Refactor lane makes the
// code better and changes no behaviour"): lane-rust.json, lane-rust2.json, vip-rust.json, queue-seen-rust.json,
// builders-rust.json, .rust-idle, the plans' prefix rust-, and the key rust in holds.json, queue-turns.json and
// sessions.json take the new names. Run by start while the Rust runner is down. Ends by writing state/.lane-refactor; run
// again, it finds nothing to move.
import { existsSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { update, withLock } from './records.mjs'

export const LANE_REFACTOR = '.lane-refactor'

const FILES = [['lane-rust.json', 'lane-refactor.json'], ['lane-rust2.json', 'lane-refactor2.json'], ['vip-rust.json', 'vip-refactor.json'],
  ['queue-seen-rust.json', 'queue-seen-refactor.json'], ['builders-rust.json', 'builders-refactor.json'], ['.rust-idle', '.refactor-idle'],
  ['PAUSED-rust', 'PAUSED-refactor'], ['STOP-rust', 'STOP-refactor'], ['PAUSE-AT-rust', 'PAUSE-AT-refactor']]

// <from> in <dir> given the name <to>; true when it moved. <to> already there (only new code wrote it): <from> goes
function move(dir, from, to) {
  if (!existsSync(join(dir, from))) return false
  if (existsSync(join(dir, to))) rmSync(join(dir, from), { force: true })
  else renameSync(join(dir, from), join(dir, to))
  return true
}

// The key rust given the name refactor in <record> and in its own maps (holds.json: paused, stopped, waiting); how many moved
function rekeyed(record) {
  let n = 0
  if (!record || typeof record !== 'object') return n
  if ('rust' in record) {
    record.refactor ??= record.rust
    delete record.rust
    n++
  }
  for (const value of Object.values(record)) if (value && typeof value === 'object' && !Array.isArray(value) && 'rust' in value) n += rekeyed(value)
  return n
}

// The state of the tools root <t> given the Refactor lane's names; how many files and keys moved (0: nothing, or done)
export function moveToRefactor(t) {
  const s = join(t, 'state')
  if (!existsSync(s) || existsSync(join(s, LANE_REFACTOR))) return 0
  return withLock(join(s, `${LANE_REFACTOR}.lock.d`), () => (existsSync(join(s, LANE_REFACTOR)) ? 0 : moveAll(s)))
}

function moveAll(s) {
  let moved = 0
  for (const [from, to] of FILES) moved += Number(move(s, from, to))
  const plans = join(s, 'plans')
  if (existsSync(plans)) {
    for (const name of readdirSync(plans).filter((n) => n.startsWith('rust-'))) moved += Number(move(plans, name, `refactor-${name.slice(5)}`))
  }
  for (const name of ['holds.json', 'queue-turns.json', 'sessions.json']) {
    const file = join(s, name)
    if (!existsSync(file)) continue
    update(file, {}, (record) => {
      moved += rekeyed(record)
    })
  }
  writeFileSync(join(s, LANE_REFACTOR), isoSeconds(new Date()) + '\n')
  return moved
}
