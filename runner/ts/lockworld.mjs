// The lock's world (runner/ts/hold.ts), read and written for real: the lock folders and their pid, the processes
// alive; state/STOPPED and the clock are the waits' (waitsworld.mjs).
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { sleep, waitsWorld } from './waitsworld.mjs'
import { alive, readText } from './world.mjs'

// The LockWorld of runner/ts/hold.ts
export function lockWorld(f) {
  return {
    stopped: waitsWorld(f).stopped,
    sleep,
    make: (lock) => {
      try {
        mkdirSync(lock)
        return true
      } catch {
        return false
      }
    },
    mark: (lock, pid) => {                          // not written: held all the same, as bash's echo did
      try {
        writeFileSync(join(lock, 'pid'), pid + '\n')
      } catch {}
    },
    holder: (lock) => readText(join(lock, 'pid')).trim(),
    alive,
    drop: (lock) => rmSync(lock, { recursive: true, force: true }),
  }
}
