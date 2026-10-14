// What a runner waits for at the ship lock: runner/ts/hold.ts says it once in queue.log ("  waits for the bug runner's
// release v1.154.3, then pushes the queue change") and nothing more until it has the lock, so it waits while that is
// its last line. The watchdog's lines, the groom's and the docs sweep's are no runner's.
import type { LockWait } from '../model.ts'
import { NOT_A_LANE } from './hang.ts'

const WAITS = /^ {2}waits for (.+?), then (.+)$/

// <lines>: a runner's own queue.log lines, its tag taken off; null when it does not wait for the lock
export function lockWait(lines: string[]): LockWait | null {
  for (let i = lines.length - 1; i >= 0; i--) {
    const l = lines[i]!
    if (NOT_A_LANE.test(l)) continue
    const m = WAITS.exec(l.slice(17))
    return m ? { holder: m[1]!, then: m[2]!, since: l.slice(11, 16) } : null
  }
  return null
}
