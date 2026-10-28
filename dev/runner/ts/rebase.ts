// An item moved onto a main that moved (it was run-queue.sh's rebase_fix, and the two replays that called it: the
// push's over a release or the other runner's item, the loop's onto the item before after a fix): git's rebase, with
// the merge drivers (CHANGELOG.md, WORK.md, the test ratchet) and runner/rebase-resolve.sh (docs pictures); any other
// clash gets one short session in the fix folder. A session the network or the API dropped: the same rebase again
// later, never a stop (2026-10-06: the Mac offline for an hour; the maintainer: "yes go"). Pure: the runner's world
// comes in as a RebaseWorld, the real one in shipworld.mjs.
import { short, shown } from './names.ts'
import type { SessionEnd } from './session.ts'

export const FIRST_WAIT = 300                       // seconds before the rebase again after the network dropped,
export const LONGEST_WAIT = 3600                    // doubled each time up to an hour

export type RebaseWorld = {
  fix: string                                       // the fix folder: ../pr-watch-work/fix (the bug runner's bugfix, the tests runner's testfix-fix)
  fetch(): void                                     // git fetch origin in ../pr-watch, its SSH noise left out
  isAncestor(a: string, b: string): boolean
  mergeBase(a: string, b: string): string
  resolve(ref: string): string                      // the sha a name (origin/main) points at now
  head(dir: string): string                         // the sha checked out in that folder
  checkout(dir: string, sha: string): boolean       // <sha> checked out there, detached
  fixTree(sha: string): boolean                     // the fix folder clean at <sha> (a worktree of ../pr-watch)
  // <sha> checked out in <dir>, its commits after <from> ('': those not on <onto>) rebased onto <onto>: git's rebase,
  // else rebase-resolve.sh; false: the rebase stopped (left as it is)
  rebase(dir: string, sha: string, onto: string, from: string): boolean
  conflicts(dir: string): string[]                  // the files a stopped rebase left in conflict there
  abort(dir: string): void                          // a stopped rebase there given up
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in ../pr-watch
  say(line: string): void                           // a queue.log line
  sleep(seconds: number): void
}

// The rebase session's task; <fix>: the fix folder's name. It runs no tests, as the build and the fix sessions: the
// ship checks only that scripts parse and the tests job tests each release (2026-10-07: a rebase session that ran a
// test module was refused it, ended FAILED, and the bug runner stopped for 12 h)
export const rebasePrompt = (sha: string, onto: string, from: string, fix: string) => `A rebase stopped with ` +
  `conflicts in ${fix}: the queue item ${sha} (commits ${from}..${sha}) is being moved onto ${onto} (main, or ` +
  'the item before it after a fix). You are a fresh pr-watch session started by the queue runner; nobody is ' +
  `watching. Read WORK.md's Rules for building. In ${fix} only: resolve each conflict keeping both sides' ` +
  `intent; where both sides changed the same words for the same reason, keep ${onto}'s. CHANGELOG.md: the item's ` +
  "'### ' section under '## Unreleased', released sections untouched. Then GIT_EDITOR=true git rebase --continue " +
  'until it is done, and check that the Python and shell files you resolved still parse (python3 -m py_compile, ' +
  'bash -n); fix what does not there (amend). Run no tests at all, not even a module or a test file: the tests job ' +
  'tests each release. Do not touch ../pr-watch-work/dev, ../pr-watch-work/bugs or ../pr-watch-work/test. Never end your reply ' +
  'while something of yours runs. End with exactly one last line: READY <full sha of the rebased item> rebase, or ' +
  'FAILED rebase · <why>.'

// <from>..<sha> moved onto <onto> in the fix folder: the new sha, '' when it could not
export async function rebaseFix(w: RebaseWorld, sha: string, onto: string, from: string): Promise<string> {
  const target = w.resolve(onto)                    // main as the session got it: it may move while the session runs
  for (let wait = FIRST_WAIT; ; wait = Math.min(wait * 2, LONGEST_WAIT)) {
    w.fixTree(sha)
    if (w.rebase(w.fix, sha, onto, from)) return w.head(w.fix)
    w.say(`  ${short(sha)} clashes with main (${w.conflicts(w.fix).join(' ')}): a short session settles it`)
    const end = await w.session(rebasePrompt(sha, onto, from, shown(w.fix)), 'rebase')
    const moved = end.result.startsWith('READY') ? end.result.split(/\s+/)[1] ?? '' : ''
    if (moved && w.isAncestor(target, moved)) return moved
    w.abort(w.fix)
    if (!end.offline && !end.login) return ''
    w.say(end.login ? '  the login failed: the rebase again once it works'   // the login wait holds the next session
      : `  the network or the API is down: the rebase again in ${wait / 60} min`)
    if (!end.login) w.sleep(wait)
    w.fetch()
  }
}

// <sha>'s commits after <from> ('': those not on <onto>) replayed onto <onto> in <dir>, checked out there: git's
// rebase, else rebaseFix's session. The new sha, '' when it could not
export async function replay(w: RebaseWorld, dir: string, sha: string, onto: string, from: string): Promise<string> {
  if (w.rebase(dir, sha, onto, from)) return w.head(dir)
  w.abort(dir)
  const moved = await rebaseFix(w, sha, onto, from || w.mergeBase(onto, sha))
  return moved && w.checkout(dir, moved) ? w.head(dir) : ''
}
