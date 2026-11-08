// Antigravity's two files in state/ (the maintainer, 2026-10-30: "make sure antigravity usage doesn't block work, if
// exhausted, switch"): the master switch antigravity.on (as api-key.on, apikey.mjs), and antigravity-until, the seconds
// since 1970 Antigravity rests until after a refusal (runner/ts/agy.ts). Beside them antigravity-misses counts the
// sessions in a row that ended with no result and no refusal: two count as a refusal.
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { quotaOf } from './agy.ts'

// <name>'s file in state/; a pool's other than Claude's has its name before its last word (antigravity-gemini-until, antigravity-flash-until)
const file = (stateDir, name, pool = 'claude') => join(stateDir, pool === 'claude' ? name : name.replace('antigravity-', `antigravity-${pool}-`))
const secondsOf = (stateDir, pool) => Number(readFileSync(file(stateDir, 'antigravity-until', pool), 'utf8').trim()) || 0

// The switch on (the flag, and no wait: a press means try now) or off (no flag)
export function setAntigravity(stateDir, on) {
  if (on) {
    writeFileSync(file(stateDir, 'antigravity.on'), 'x')
    for (const pool of ['claude', 'gemini', 'flash']) {
      rmSync(file(stateDir, 'antigravity-until', pool), { force: true })
      noMiss(stateDir, pool)
    }
  } else rmSync(file(stateDir, 'antigravity.on'), { force: true })
}

// A wait of <pool> still ahead that the devboard's last quota read (under 15 minutes old, state/.progress-quota.json, newer than
// the wait) shows over: the pool has more than 0 % left. The wait file is removed. The devboard does the same after each
// read (board-window/src/stalewait.rs), but only while it is open (2026-11-07: Argon at 100 % stayed off for a day)
function staleWait(stateDir, now, pool) {
  try {
    const text = readFileSync(join(stateDir, '.progress-quota.json'), 'utf8')
    const q = quotaOf(text, pool, now)
    const wait = file(stateDir, 'antigravity-until', pool)
    if (!q || q.percent <= 0 || statSync(wait).mtimeMs >= JSON.parse(text).at * 1000) return false
    rmSync(wait, { force: true })
    return true
  } catch {
    return false                                    // no read, no wait file
  }
}

// The switch is on and no wait of <pool> runs at <now> (a Date)
export function agyReady(stateDir, now, pool = 'claude') {
  if (!existsSync(file(stateDir, 'antigravity.on'))) return false
  try {
    return secondsOf(stateDir, pool) * 1000 <= now.getTime() || staleWait(stateDir, now, pool)
  } catch {
    return true                                     // no wait file
  }
}

// <pool> rests until <until> (seconds since 1970), the later of that and a wait already there; true when no wait
// was ahead before (the one that says it)
export function rest(stateDir, until, now = new Date(), pool = 'claude') {
  let before = 0
  try {
    before = secondsOf(stateDir, pool)
  } catch {
    before = 0
  }
  writeFileSync(file(stateDir, 'antigravity-until', pool), `${Math.round(Math.max(before, until))}\n`)
  noMiss(stateDir, pool)
  return before * 1000 <= now.getTime()
}

// One more session in a row that ended with no result and no refusal: the count so far
export function missed(stateDir, pool = 'claude') {
  let count = 0
  try {
    count = Number(readFileSync(file(stateDir, 'antigravity-misses', pool), 'utf8').trim()) || 0
  } catch {
    count = 0
  }
  writeFileSync(file(stateDir, 'antigravity-misses', pool), `${count + 1}\n`)
  return count + 1
}

// A session on Antigravity answered: the run of misses ends
export const noMiss = (stateDir, pool = 'claude') => rmSync(file(stateDir, 'antigravity-misses', pool), { force: true })
