// One step at a time (it was runner/common.sh's hold): the ship lock (the two runners and a doctor take turns to push
// and release) and the tools runner's land lock are folders; whoever made the folder holds it, its pid inside. A holder
// that is gone lets go. While stopping now none is taken: a step under way finishes, then the stop ends everything
// (runner/stop.sh). Pure: the lock's world comes in as a LockWorld, the real one from cli.mjs (waitsworld.mjs).
import { stopsNow, type WaitsWorld } from './waits.ts'

export const LOOK = 5                               // seconds between two tries

export type LockWorld = Pick<WaitsWorld, 'stopped' | 'sleep'> & {
  make(lock: string): boolean                       // made the folder now: false when it was there
  mark(lock: string, pid: string): void             // its holder's pid, in <lock>/pid
  holder(lock: string): string                      // that pid, '' when none
  alive(pid: string): boolean
  drop(lock: string): void                          // the folder gone
}

// Returns once <lock> is held for <pid> (the runner's own process: bash 3.2 has no BASHPID)
export function hold(w: LockWorld, lock: string, pid: string) {
  for (;;) {
    if (!stopsNow(w.stopped()) && w.make(lock)) {
      w.mark(lock, pid)
      if (!stopsNow(w.stopped())) return
      w.drop(lock)                                  // Stop now came this moment: let go again
    }
    const p = w.holder(lock)
    if (p && !w.alive(p)) {                         // its holder is gone
      w.drop(lock)
      continue
    }
    w.sleep(LOOK)
  }
}
