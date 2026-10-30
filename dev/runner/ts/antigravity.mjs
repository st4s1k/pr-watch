// Antigravity's two files in state/ (the maintainer, 2026-10-30: "make sure antigravity usage doesn't block work, if
// exhausted, switch"): the master switch antigravity.on (as api-key.on, apikey.mjs), and antigravity-until, the seconds
// since 1970 Antigravity rests until after a refusal (runner/ts/agy.ts). Beside them antigravity-misses counts the
// sessions in a row that ended with no result and no refusal: two count as a refusal.
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const file = (stateDir, name) => join(stateDir, name)
const secondsOf = (stateDir) => Number(readFileSync(file(stateDir, 'antigravity-until'), 'utf8').trim()) || 0

// The switch on (the flag, and no wait: a press means try now) or off (no flag)
export function setAntigravity(stateDir, on) {
  if (on) {
    writeFileSync(file(stateDir, 'antigravity.on'), 'x')
    rmSync(file(stateDir, 'antigravity-until'), { force: true })
    noMiss(stateDir)
  } else rmSync(file(stateDir, 'antigravity.on'), { force: true })
}

// The switch is on and no wait runs at <now> (a Date)
export function agyReady(stateDir, now) {
  if (!existsSync(file(stateDir, 'antigravity.on'))) return false
  try {
    return secondsOf(stateDir) * 1000 <= now.getTime()
  } catch {
    return true                                     // no wait file
  }
}

// Antigravity rests until <until> (seconds since 1970), the later of that and a wait already there; true when no wait
// was ahead before (the one that says it)
export function rest(stateDir, until, now = new Date()) {
  let before = 0
  try {
    before = secondsOf(stateDir)
  } catch {
    before = 0
  }
  writeFileSync(file(stateDir, 'antigravity-until'), `${Math.round(Math.max(before, until))}\n`)
  noMiss(stateDir)
  return before * 1000 <= now.getTime()
}

// One more session in a row that ended with no result and no refusal: the count so far
export function missed(stateDir) {
  let count = 0
  try {
    count = Number(readFileSync(file(stateDir, 'antigravity-misses'), 'utf8').trim()) || 0
  } catch {
    count = 0
  }
  writeFileSync(file(stateDir, 'antigravity-misses'), `${count + 1}\n`)
  return count + 1
}

// A session on Antigravity answered: the run of misses ends
export const noMiss = (stateDir) => rmSync(file(stateDir, 'antigravity-misses'), { force: true })
