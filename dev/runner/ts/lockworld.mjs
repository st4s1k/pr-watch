// The lock's world (runner/ts/hold.ts), read and written for real: the lock folders, their pid and what their holder
// does, the processes alive, the waiter's queue.log line; state/STOPPED and the clock are the waits' (waitsworld.mjs).
import { mkdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { hm } from '../../devboard/hooks/reader/clock.ts'
import { sleep, waitsWorld } from './waitsworld.mjs'
import { alive, readText, sayer } from './world.mjs'

// A file in the lock: not written, held all the same, as bash's echo did
const put = (lock, name, text) => {
  try {
    writeFileSync(join(lock, name), text + '\n')
  } catch {}
}

// The LockWorld of runner/ts/hold.ts
export function lockWorld(f) {
  return {
    stopped: waitsWorld(f).stopped,
    sleep,
    say: sayer(f),
    make: (lock) => {
      try {
        mkdirSync(lock)
        return true
      } catch {
        return false
      }
    },
    mark: (lock, pid) => put(lock, 'pid', pid),
    note: (lock, words) => put(lock, 'for', words),
    holder: (lock) => readText(join(lock, 'pid')).trim(),
    noted: (lock) => readText(join(lock, 'for')).trim(),
    alive,
    since: (lock) => {
      try {
        return hm(statSync(lock).mtime)
      } catch {
        return ''
      }
    },
    drop: (lock) => rmSync(lock, { recursive: true, force: true }),
  }
}
