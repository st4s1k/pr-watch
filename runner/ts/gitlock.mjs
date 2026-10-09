// A git folder's index.lock, read and removed for real (runner/ts/checkout.ts decides): its age, and whether a git
// still holds it (lsof: a process has it open, or a git process works in the folder). A lsof that does not run says
// held: the lock is never removed blind.
import { spawnSync } from 'node:child_process'
import { realpathSync, rmSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import { gitOut } from './world.mjs'

const LSOF = '/usr/sbin/lsof'

// The folder's index.lock (a worktree's is in its main repo's .git/worktrees)
const lockOf = (folder) => resolve(folder, gitOut(folder, 'rev-parse', '--git-path', 'index.lock') || '.git/index.lock')

const lsof = (...args) => {                          // what it printed; null when it did not run
  const ran = spawnSync(LSOF, args, { encoding: 'utf8' })
  return ran.error || ran.status > 1 ? null : ran.stdout ?? ''   // 1: nothing found
}

// A process has <lock> open, or a git process works in <folder> or below it
function held(folder, lock) {
  const open = lsof('-t', lock)
  const cwds = lsof('-a', '-c', '/^git$/', '-d', 'cwd', '-Fn')
  if (open === null || cwds === null) return true
  const real = realpathSync(folder)
  const there = cwds.split('\n').filter((l) => l.startsWith('n')).map((l) => l.slice(1))
  return open.trim() !== '' || there.some((d) => d === real || d.startsWith(real + '/'))
}

// <folder>'s index.lock: its minutes and whether a git holds it; null when there is none
export function indexLock(folder, now = Date.now()) {
  const lock = lockOf(folder)
  let made
  try {
    made = statSync(lock).mtimeMs
  } catch {
    return null
  }
  return { minutes: Math.floor((now - made) / 60000), held: held(folder, lock) }
}

export const unlock = (folder) => rmSync(lockOf(folder), { force: true })
