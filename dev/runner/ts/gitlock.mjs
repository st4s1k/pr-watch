// A git folder's index.lock, read and removed for real (runner/ts/checkout.ts decides): its age, and whether a git
// still holds it (lsof: a process has it open, or a git process works in the folder; with no lsof, Linux's /proc says
// the same). When neither can be read, it says held: the lock is never removed blind.
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, readlinkSync, realpathSync, rmSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import { gitOut } from './world.mjs'

const LSOF = ['/usr/sbin/lsof', '/usr/bin/lsof'].find((p) => existsSync(p))

// The folder's index.lock (a worktree's is in its main repo's .git/worktrees)
const lockOf = (folder) => resolve(folder, gitOut(folder, 'rev-parse', '--git-path', 'index.lock') || '.git/index.lock')

const lsof = (...args) => {                          // what it printed; null when it did not run
  if (!LSOF) return null
  const ran = spawnSync(LSOF, args, { encoding: 'utf8' })
  return ran.error || ran.status > 1 ? null : ran.stdout ?? ''   // 1: nothing found
}

const read = (fn) => {                               // a /proc read; null when the process has gone
  try {
    return fn()
  } catch {
    return null
  }
}

// Without lsof, from /proc: [is <lock> open by a process, the working folders of the git processes]; null when no /proc
function procHolds(lock) {
  if (!existsSync('/proc/self/fd')) return null
  const real = read(() => realpathSync(lock))
  if (real === null) return null
  let open = false
  const cwds = []
  for (const pid of readdirSync('/proc').filter((d) => /^\d+$/.test(d))) {
    const fds = read(() => readdirSync(`/proc/${pid}/fd`)) ?? []
    if (fds.some((fd) => read(() => readlinkSync(`/proc/${pid}/fd/${fd}`)) === real)) open = true
    if (read(() => readFileSync(`/proc/${pid}/comm`, 'utf8').trim()) === 'git') {
      cwds.push(read(() => readlinkSync(`/proc/${pid}/cwd`)))
    }
  }
  return { open, cwds: cwds.filter(Boolean) }
}

// [is <lock> open by a process, the working folders of the git processes]; null when neither lsof nor /proc ran
function holders(lock) {
  const open = lsof('-t', lock)
  const cwds = lsof('-a', '-c', '/^git$/', '-d', 'cwd', '-Fn')
  if (open !== null && cwds !== null) {
    return { open: open.trim() !== '', cwds: cwds.split('\n').filter((l) => l.startsWith('n')).map((l) => l.slice(1)) }
  }
  return LSOF ? null : procHolds(lock)
}

// A process has <lock> open, or a git process works in <folder> or below it
function held(folder, lock) {
  const found = holders(lock)
  if (found === null) return true
  const real = realpathSync(folder)
  return found.open || found.cwds.some((d) => d === real || d.startsWith(real + '/'))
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
