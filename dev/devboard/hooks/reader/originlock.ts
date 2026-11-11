// The lock on origin as the board says it (board-window/src/control/originlock.rs writes state/origin-lock.json): another Mac's host and
// since when, or that the network keeps this Mac from it; '' while this Mac may build. run-queue.sh status says it in Rust
// (board-window/src/control/status.rs).
import { originLockFile, type OriginLockFile } from '../statefiles.ts'
import { when } from './clock.ts'

// origin-lock.json's text as read: null when there is none or it is no JSON
export function lockOf(text: string): OriginLockFile | null {
  try {
    return originLockFile(JSON.parse(text || 'null'))
  } catch {
    return null
  }
}

// " since 14:41" (pr-watch's way to say a time), '' when it has no time
const since = (l: OriginLockFile, now: Date) => {
  const at = new Date(l.since)
  return Number.isNaN(at.getTime()) ? '' : ' since ' + when(at, now)
}

// Why no build starts, '' while this Mac may build (or holds nothing)
export function lockWords(l: OriginLockFile | null, now: Date): string {
  if (!l) return ''
  if (l.offline) return l.mine ? 'no network: the lock on origin is not renewed, so no new build starts'
    : 'no network: the lock on origin cannot be taken, so no build starts'
  return l.mine ? '' : `another Mac runs the builds: ${l.host}${since(l, now)}`
}
