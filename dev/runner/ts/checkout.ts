// The tests job's checkout of a release in ../pr-watch-work/test. A checkout that an index.lock stops, when no git holds the
// lock and it is older than 10 min, removes it and tries once more: a git that was killed left it (2026-10-09: one left
// at 04:47, during a suite, kept v1.126.0 from being tested). A lock that a running git holds stays: that git is still
// at work. Pure: git and the lock come in as a CheckoutWorld, the real one from testsworld.mjs and gitlock.mjs.

export const STALE = 10                             // minutes a lock that no git holds must be old before it goes

export type Lock = { minutes: number; held: boolean }   // its age; held: a git works in the folder or has it open

export type CheckoutWorld = {
  checkout(sha: string): string                     // ../pr-watch-work/test at <sha>: '' when done, else what git said
  indexLock(): Lock | null                          // ../pr-watch-work/test's index.lock; null when there is none
  unlock(): void                                    // removes it
  say(line: string): void
}

// ../pr-watch-work/test at <sha>, the commit of release <tag>: '' when done, else what git said
export function checkout(w: CheckoutWorld, sha: string, tag: string): string {
  const git = w.checkout(sha)
  if (!git.includes('index.lock')) return git
  const lock = w.indexLock()
  if (!lock || lock.held || lock.minutes < STALE) return git
  w.unlock()
  w.say(`tests ${tag}: removed an index.lock of ${lock.minutes} min in ../pr-watch-work/test that no git held`)
  return w.checkout(sha)
}
