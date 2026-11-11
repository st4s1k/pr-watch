// What node keeps of a release (the cut itself is Rust's: board-window/src/ship/release.rs, which has a copy of nextVersion:
// change both or neither): the next version by CHANGELOG.md's Unreleased section, and when the watchdog cuts what is left on
// main (it starts `run-queue.sh release`).
import { splitLines } from '../../devboard/hooks/reader/io.ts'

export const GAP = 3600                            // seconds: the watchdog cuts what is left once the newest tag is this old

export type Kind = '' | 'minor' | 'patch'

// What the watchdog reads for its cut (watchworld.mjs, releasetime.mjs)
export type ReleaseWorld = {
  newestTag(): string                               // the newest vX.Y.Z tag, '' when none
  changelogAt(sha: string): string                  // CHANGELOG.md at <sha>
  shippedSince(sha: string): string[]               // the files the app ships that changed between the newest tag and <sha>
  seconds(): number                                 // now, seconds since 1970
  tagAt(): number                                   // when the newest tag was cut, seconds since 1970; 0 when none
}

// The version after <last> (vX.Y.Z; '' as v0.0.0) for this changelog and kind; '' when it has no Unreleased section on
// top. No kind (a cut by hand): minor when the section has an **Added**
export function nextVersion(last: string, changelog: string, kind: Kind = ''): string {
  const lines = splitLines(changelog)
  const top = lines.findIndex((l) => l.startsWith('## '))
  if (top < 0 || !lines[top]!.startsWith('## Unreleased')) return ''
  const end = lines.findIndex((l, i) => i > top && l.startsWith('## '))
  const added = kind ? kind === 'minor' : lines.slice(top + 1, end < 0 ? undefined : end).some((l) => l.includes('**Added**'))
  const [major = 0, minor = 0, patch = 0] = last.replace(/^v/, '').split('.').map((n) => Number(n) || 0)
  return added ? `v${major}.${minor + 1}.0` : `v${major}.${minor}.${patch + 1}`
}

// Whether main at <sha> has a release to cut: a file the app ships changed since the newest tag and CHANGELOG.md has an
// Unreleased section on top
export const appUnreleased = (w: Pick<ReleaseWorld, 'shippedSince' | 'changelogAt' | 'newestTag'>, sha: string) =>
  w.shippedSince(sha).length > 0 && nextVersion(w.newestTag(), w.changelogAt(sha)) !== ''

// Whether the watchdog cuts now: main has app changes and an Unreleased section after the newest tag, and that tag is 1 h old (so nothing finished
// waits overnight: a day with no release at 21:00 has its tag over 21 h old)
export const cutDue = (now: number, tagAt: number, unreleased: boolean) => unreleased && tagAt + GAP <= now
