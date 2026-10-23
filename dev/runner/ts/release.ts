// A release of main's head as the next version (it was run-queue.sh's release_cut): minor when CHANGELOG.md's
// Unreleased section has an **Added**, else patch; nothing when it has no Unreleased section (a test-only fix: it
// ships with the next release). bin/release.sh cuts it in ../pr-watch-work/release. A cut that fails because main moved
// under it (a push from outside the ship lock, 2026-10-09) is cut again at main's new head. A ticket session that
// waits for the Mac holds the cut (macwait.ts). Pure: the runner's world comes in as a ReleaseWorld, the real one in
// shipworld.mjs.
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { holdWhile, type MacWaitWorld } from './macwait.ts'
import { short } from './names.ts'

export const GAP = 3 * 3600                        // seconds: the watchdog cuts what is left once the newest tag is this old
export const RECUTS = 3                             // a cut that main moved under is cut again at most 3 times

export type ReleaseWorld = MacWaitWorld & {
  fetch(): void                                     // git fetch origin in ../pr-watch, its SSH noise left out
  mainHead(): string                                // origin/main's sha
  newestTag(): string                               // the newest vX.Y.Z tag, '' when none
  changelogAt(sha: string): string                  // CHANGELOG.md at <sha>
  cut(version: string, sha: string): boolean        // bin/release.sh <version> on <sha>, in ../pr-watch-work/release; what
                                                    // it says in sessions/release-<version>.log
  keepFailed(version: string): string               // that log kept as release-<version>-failed-<HHMM>.log: its path
  seconds(): number                                 // now, seconds since 1970
  tagAt(): number                                   // when the newest tag was cut, seconds since 1970; 0 when none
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

// main's head released as the next version; said in queue.log either way (a release that fails stops nothing). No suite
// runs first: the tests job tests each release (the maintainer, 2026-10-23: "tests go along but don't decide the release")
export function releaseCut(w: ReleaseWorld) {
  holdWhile(w)                                      // a ticket session waits for the Mac: no cut starts (it runs under
                                                    // the ship lock: the other runner's ship holds too)
  w.fetch()
  let head = w.mainHead()
  for (let again = 0; ; again++) {
    const next = nextVersion(w.newestTag(), w.changelogAt(head))
    if (!next) {
      w.say('  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)')
      return
    }
    if (w.cut(next, head)) {
      w.say(`  released ${next}`)
      return
    }
    const log = w.keepFailed(next)
    w.fetch()
    const moved = w.mainHead()
    // its own fault, its own push (its tag is out: what failed came after it) or main keeps moving: the doctor
    if (moved === head || w.newestTag() === next || again === RECUTS) {
      w.say(`  release ${next} failed (see ${log})`)
      return
    }
    w.say(`  main moved during the cut: cut again at ${short(moved)}`)
    head = moved
  }
}

// Whether the watchdog cuts now: main has commits after the newest tag and that tag is 3 h old (so nothing finished
// waits overnight: a day with no release at 21:00 has its tag over 21 h old)
export const cutDue = (now: number, tagAt: number, unreleased: boolean) => unreleased && tagAt + GAP <= now
