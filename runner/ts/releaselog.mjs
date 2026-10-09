// Where a release's cut writes what bin/release.sh says, and a failed cut's log kept under its own name, so the next
// cut of the same version (it writes its log afresh) does not wipe the reason (2026-10-09: the bug runner's cut of
// v1.132.2 wrote over the build runner's failed one)
import { existsSync, renameSync } from 'node:fs'
import { join } from 'node:path'
import { hm } from '../../devboard/hooks/reader/clock.ts'

// sessions/release-<version>.log in the tools folder <t>
export const releaseLog = (t, version) => join(t, 'sessions', `release-${version}.log`)

// <log> (release-<version>.log) moved to release-<version>-failed-<HHMM>.log, -2, -3 … when that name is taken; the
// path it is at now (<log> itself when the cut wrote none)
export function keepFailed(log, now = new Date()) {
  if (!existsSync(log)) return log
  const base = log.replace(/\.log$/, `-failed-${hm(now).replace(':', '')}`)
  let kept = `${base}.log`
  for (let n = 2; existsSync(kept); n++) kept = `${base}-${n}.log`
  renameSync(log, kept)
  return kept
}
