// A release of main's head as the next version (it was run-queue.sh's release_cut): minor when CHANGELOG.md's
// Unreleased section has an **Added**, else patch; nothing when it has no Unreleased section (a test-only fix: it
// ships with the next release). bin/release.sh cuts it in ../pr-watch-release. Pure: the runner's world comes in as a
// ReleaseWorld, the real one from cli.mjs (shipworld.mjs).
import { splitLines } from '../../devboard/hooks/reader/io.ts'

export type ReleaseWorld = {
  fetch(): void                                     // git fetch origin in ../pr-watch, its SSH noise left out
  mainHead(): string                                // origin/main's sha
  newestTag(): string                               // the newest vX.Y.Z tag, '' when none
  changelogAt(sha: string): string                  // CHANGELOG.md at <sha>
  cut(version: string): boolean                     // bin/release.sh <version> on origin/main, in ../pr-watch-release
  releaseLog(version: string): string               // where it wrote what it said: sessions/release-<version>.log
  say(line: string): void                           // a queue.log line
}

// The version after <last> (vX.Y.Z; '' as v0.0.0) for this changelog; '' when it has no Unreleased section on top
export function nextVersion(last: string, changelog: string): string {
  const lines = splitLines(changelog)
  const top = lines.findIndex((l) => l.startsWith('## '))
  if (top < 0 || !lines[top]!.startsWith('## Unreleased')) return ''
  const end = lines.findIndex((l, i) => i > top && l.startsWith('## '))
  const added = lines.slice(top + 1, end < 0 ? undefined : end).some((l) => l.includes('**Added**'))
  const [major = 0, minor = 0, patch = 0] = last.replace(/^v/, '').split('.').map((n) => Number(n) || 0)
  return added ? `v${major}.${minor + 1}.0` : `v${major}.${minor}.${patch + 1}`
}

// main's head released as the next version; said in queue.log either way (a release that fails stops nothing)
export function releaseCut(w: ReleaseWorld) {
  w.fetch()
  const next = nextVersion(w.newestTag(), w.changelogAt(w.mainHead()))
  if (!next) {
    w.say('  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)')
    return
  }
  w.say(w.cut(next) ? `  released ${next}` : `  release ${next} failed (see ${w.releaseLog(next)})`)
}
