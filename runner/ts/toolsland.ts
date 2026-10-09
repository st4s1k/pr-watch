// A tools item from built to merged or parked (it was runner/tools-runner.sh's land and the steps it took): the
// runner's own check (devboard/check.sh, never the session's word) on a clean worktree, rebased on a main that moved
// (no new check after a passed one when main gained only work.md, specs or notes); one fix session when it fails; a
// fast-forward merge into the tools' main under the land lock (Stop now lets it finish), the item under work.md's Done
// with its commit and the commit's paragraph; then the runners restart when runner files changed, and the board
// reloads by itself. Still failing, a clash with main or a session that asks: the item goes under work.md's "Waiting
// for the maintainer", its branch kept for a look. Each stage in state/tools-flight.json (runner/tools-flight.py), for
// the dev board's Tools In flight. Pure: the runner's world comes in as a LandWorld, the real one in toolsworld.mjs.
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { short } from './names.ts'
import type { SessionEnd } from './session.ts'
import type { WaitsWorld } from './waits.ts'

export const CUT_WAIT = 1800                        // seconds before the check again after the network cut a fix
                                                    // session
export const MERGE_LOOK = 120                       // between two tries of a merge that waits
export const EDIT_LOOK = 60                         // between two looks at a work.md being edited in the live folder
export const NAMED = 5                              // the files a reason names, at most

// Merged: the runners restart after their items (bash and node keep the code they started with); the runner's
// TypeScript reads the runner's state files the board's way (devboard/hooks/reader/, statefiles.ts)
export const RUNNER_FILES = /^(run-queue\.sh|runner\/|board\/|usage\/|hooks\/|devboard\/hooks\/(reader\/|statefiles\.ts$))/

// Words only, never code: main gaining only these after a passed check merges with no new check (the pr-watch-dev
// session, 2026-10-08: one item checked five times in 14 min, each time a queue or spec commit landed on main)
export const NOTES = /^(work\.md$|specs\/|notes\/|mockups\/|runner\/charter\.md$)/
export const notesOnly = (files: string[]) => files.every((f) => NOTES.test(f))

export type LandWorld = Pick<WaitsWorld, 'say' | 'sleep'> & {
  t: string                                         // the tools root, the live folder
  wt: string                                        // the item's worktree: ~/Workspace/pr-watch-tools.wt/runner
  flight(args: string[]): void                      // runner/tools-flight.py <args>: the board's Tools In flight
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in the worktree
  read(path: string): string                        // '' when none
  head(dir: string): string                         // the sha checked out there
  branchNow(): string                               // the worktree's branch, '' when none
  checkoutBranch(branch: string): void              // the worktree on <branch>, made at its HEAD
  dirty(): string[]                                 // the worktree's files changed or new
  ahead(branch: string): number                     // its commits after main, 0 when it has none or is not there
  onMain(): boolean                                 // main is under the worktree's HEAD
  rebaseOnMain(): string[] | null                   // the worktree rebased on main: null; else the files that clash,
                                                    // the rebase given up
  check(log: string): boolean                       // devboard/check.sh --no-update in the worktree, its output in <log>
  mainSha(): string                                 // the tools' main
  liveBranch(): string                              // the live folder's branch
  mainUnder(branch: string): boolean                // main is under <branch>: a fast-forward
  changedOnBranch(branch: string): string[]         // the files <branch> changes from main
  ownEdits(): string[]                              // the live folder's own changed or new files
  hold(): void                                      // the land lock held (hold.ts)
  letGo(): void
  mergeFF(branch: string): { ok: boolean; said: string }   // git merge --ff-only in the live folder
  workEdited(): boolean                             // work.md changed in the live folder, not committed
  toolsWork(args: string[]): boolean                // runner/tools-work.py <how> work.md <args>: false when it exits 1
  commitWork(message: string): boolean              // work.md committed alone in the live folder
  changedBetween(a: string, b: string): string[]    // a file moved: both its names
  changedSince(sha: string): string[] | null        // the files the worktree's HEAD changes from <sha>, a file moved:
                                                    // both its names; null when git fails
  firstAfter(from: string, to: string): string      // the first commit of <from>..<to>, '' when none
  subject(sha: string): string
  body(sha: string): string                         // its message after the title
  dropTree(branch: string): void                    // the worktree gone, and <branch> with it when named
  keepLeft(): void                                  // a rebase there given up, what it has uncommitted committed on its
                                                    // branch
  deleteBranch(branch: string): void
  restart(): string                                 // run-queue.sh restart: each runner after its item; its line (who
                                                    // restarts, who stays stopped)
  restarting(): boolean                             // a runner still waits to restart (state/.restart-*)
}

// Whether the check passed, or why not; <clash>: a clash with main, which no fix session mends
export type Verified = { ok: true } | { ok: false; why: string; clash: boolean }

// The one fix session's task, word for word as the bash said it
export const fixPrompt = (t: string, wt: string, item: string, branch: string, why: string, log: string) =>
  `You are the tools runner's fix session (runner/tools-runner.sh); nobody is watching. The item "${item}" of the ` +
  `pr-watch dev tools' queue was built and committed in ${wt} (branch ${branch}), and the runner's own check failed ` +
  `there: ${why} (its output: ${log}). In ${wt} only: find why, fix it the way the build would have (the house rules ` +
  `of ${t}/runner/prompt-tools.md apply), run devboard/check.sh --no-update until it passes (foreground), and commit ` +
  "everything (amend, or one more commit; keep the first commit's message: it becomes the item's line under " +
  `work.md's Done). Leave the worktree clean. Never touch ${t} itself (the live folder: the running runners and the ` +
  'dev board read it), its state/ or sessions/; never start, stop or signal a runner or a tmux session; never push, ' +
  'never merge into main. Never end your reply while something of yours runs. End with exactly one last line: READY ' +
  "<full sha of the branch's top commit> fix, or PARKED <why, in one line, for the maintainer>."

// What a session's result line says after its first word ("PARKED the look is not settled": the look is not settled)
const said = (result: string) => result.slice(result.indexOf(' ') + 1)

// The check's output: its last line (passed), the last "FAILED: <checks>" (failed)
export const lastLine = (log: string) => splitLines(log).at(-1) ?? ''
export const failedChecks = (log: string) =>
  (splitLines(log).filter((l) => l.startsWith('FAILED:')).at(-1) ?? '').replace(/^FAILED: */, '')

// The files the merge writes that the live folder has its own edits in (git would refuse to write over them)
export const inTheWay = (changed: string[], own: string[]) => own.filter((f) => changed.includes(f))

// The first commit's message after its title, in one plain line, its trailers left out: the item's line under Done
export function summaryOf(body: string, subject: string) {
  const text = body.split('\n').filter((l) => !/^(co-authored-by|signed-off-by):/i.test(l)).join(' ')
    .replace(/\t/g, ' ').replace(/ {2,}/g, ' ').trim()
  return text || subject
}

// The branch, rebased on the tools' main when main moved, passes devboard/check.sh in its worktree. <passed>: the
// commit that passed the check before, '' when none: only words changed since then, no new check (git failed: checked)
export function verify(w: LandWorld, branch: string, log: string, passed = ''): Verified {
  if (w.branchNow() !== branch) w.checkoutBranch(branch)   // the session's top commit
  const dirty = w.dirty().slice(0, NAMED)
  if (dirty.length) return { ok: false, clash: false, why: `uncommitted changes in the worktree: ${dirty.join(' ')}` }
  if (w.ahead(branch) <= 0) return { ok: false, clash: false, why: `nothing was committed on ${branch}` }
  if (!w.onMain()) {
    const clash = w.rebaseOnMain()
    const files = clash?.slice(0, NAMED).join(' ')
    if (clash) return { ok: false, clash: true, why: `it clashes with main (${files}): rebase it by hand` }
    w.say(`  rebased on main: ${short(w.head(w.wt))}`)
  }
  const since = passed ? w.changedSince(passed) : null
  if (since && notesOnly(since)) {
    w.say('  no new check: since it passed, main gained only work.md, specs or notes')
    return { ok: true }
  }
  if (w.check(log)) {
    w.say(`  check passed (${lastLine(w.read(log))})`)
    return { ok: true }
  }
  const failed = `(${failedChecks(w.read(log))})`
  w.say(`  check failed: ${failed}`)
  return { ok: false, clash: false, why: `devboard/check.sh failed ${failed}` }
}

// The tools' main fast-forwarded to <branch>, the land lock held (let go once the item is under Done): true; false
// when main moved meanwhile (rebase, and check again unless main gained only words). Waits while the live folder is
// off main or its own edits are in the way
export function mergeMain(w: LandWorld, branch: string): boolean {
  for (let held = ''; ; w.sleep(MERGE_LOOK)) {
    let busy = 'the live folder is not on main'
    if (w.liveBranch() === 'main') {
      if (!w.mainUnder(branch)) return false
      const mine = inTheWay(w.changedOnBranch(branch), w.ownEdits())
      busy = mine.length ? `your edits to ${mine.join(' ')} in the live folder` : ''
      if (!busy) {
        w.hold()
        const merged = w.mergeFF(branch)
        if (merged.ok) return true
        w.letGo()
        busy = merged.said
      }
    }
    if (busy === held) continue
    w.say(`  the merge waits: ${busy}`)
    w.flight(['merge', '--note', `waits: ${busy}`])
    held = busy
  }
}

// work.md on the tools' main changed by tools-work.py <args> and committed alone; waits while someone edits it there.
// False when nothing was written, the commit failed, or no Queue item has the title
export function editWork(w: LandWorld, message: string, args: string[]): boolean {
  for (let waited = false; w.workEdited(); waited = true) {
    if (!waited) w.say('  work.md has an edit in progress in the live folder: waiting for it to be committed')
    w.sleep(EDIT_LOOK)
  }
  const found = w.toolsWork(args)
  if (!w.workEdited()) return false
  if (w.commitWork(message)) return found
  w.say('  work.md: the commit failed (see queue.log)')
  return false
}

// What waits before a merged item is live: runner files, every runner's restart after its item (in a tmux session of
// its own, so this runner never waits on itself); none marked (none runs, or each one runs was stopped by you): live at
// once, a runner started later runs the new files. Else nothing (the maintainer, 2026-10-07: the board is loaded from
// its folder, and Claude Code reloads it when its files change)
export function goesLive(w: LandWorld, changed: string[]) {
  const board = changed.some((f) => f.startsWith('devboard/'))
  if (!changed.some((f) => RUNNER_FILES.test(f))) {
    w.flight(['done', '--note', board ? 'the board reloads by itself' : ''])
    return
  }
  const said = w.restart()
  w.say(`  restart on the new files${said ? ` (${said})` : ''}`)
  const also = board ? '; the board reloads by itself' : ''
  if (!w.restarting()) return w.flight(['done', '--note', `no runner to restart: each starts on the new files${also}`])
  w.flight(['live', '--note', `waits for the runners' restart, each after its item${also}`])
}

// An item that waited for the restart is live once no runner waits to restart
export function settleLive(w: LandWorld) {
  if (!w.restarting()) w.flight(['done', '--if', 'live', '--note', 'the runners restarted on it'])
}

// The item under work.md's "Waiting for the maintainer" with <why>, committed on main; its branch kept for a look
// (what the session left uncommitted committed on it first), the worktree gone
export function parkItem(w: LandWorld, item: string, branch: string, why: string) {
  w.keepLeft()
  w.dropTree('')
  let kept = branch
  if (w.ahead(branch) === 0) {                      // nothing on it to look at
    w.deleteBranch(branch)
    kept = 'none'
  }
  if (!editWork(w, `work.md: parked ${item}`, ['park', item, why, kept])) w.say(`  park: no Queue item "${item}" in work.md`)
  w.say(`  parked "${item}": ${why}${kept === 'none' ? '' : ` (its branch: ${kept})`}`)
  w.flight(['clear'])
}

// The runner's own check, one fix session when it fails, then the merge; else parked
export async function land(w: LandWorld, item: string, branch: string) {
  const log = `${w.t}/sessions/tools-check-${branch.replace(/^tools\//, '')}.log`
  for (let fixes = 0, passed = ''; ;) {
    w.flight(['check', '--note', "the runner's own check"])
    const v = verify(w, branch, log, passed)
    passed = v.ok ? w.head(w.wt) : ''
    if (v.ok) {
      const before = w.mainSha()
      w.flight(['merge', '--note', 'into the live folder'])
      if (!mergeMain(w, branch)) continue           // main moved meanwhile: rebased, checked again unless only words
      const sha = short(w.mainSha())
      w.say(`  merged ${sha} into the tools' main`)
      const first = w.firstAfter(before, sha) || sha
      if (!editWork(w, `work.md: ${item} done (${sha})`, ['done', item, sha, summaryOf(w.body(first), w.subject(first))])) {
        w.say(`  work.md: no Queue item "${item}": its Done line is there all the same`)
      }
      const changed = w.changedBetween(before, sha)
      w.dropTree(branch)
      goesLive(w, changed)
      w.letGo()
      return
    }
    if (v.clash) return parkItem(w, item, branch, v.why)
    if (fixes >= 1) return parkItem(w, item, branch, `${v.why} after a fix session (log: ${log})`)
    fixes = 1
    w.flight(['check', '--note', `a fix session: ${v.why}`])
    const end = await w.session(fixPrompt(w.t, w.wt, item, branch, v.why, log), 'fix')
    if (end.result.startsWith('READY')) continue
    if (end.result) return parkItem(w, item, branch, `the fix session says: ${said(end.result)}`)
    if (end.limited || end.offline) {
      w.say(end.limited ? `  the usage limit stopped the fix session: the check ${end.limitWait.again}`
        : '  the fix session was cut off (the network): the check again in 30 min')
      w.sleep(end.limited ? end.limitWait.seconds : CUT_WAIT)
      fixes = 0
      continue
    }
    return parkItem(w, item, branch, 'the fix session did not finish (no result line)')
  }
}
