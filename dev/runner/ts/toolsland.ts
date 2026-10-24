// A tools item from built to landed or parked (it was runner/tools-runner.sh's land and the steps it took). The tools
// are the pr-watch repo's dev/ (the maintainer, 2026-10-13: "I want to be able to continue development from any github
// host or machine, so pr-watch-tools has to become part of the repo"): an item builds in its own worktree of the repo,
// ../pr-watch-work/tools, on a branch from main as GitHub has it (origin/main), its sessions in the worktree's dev/.
// The runner's own check (devboard/check.sh, never the session's word) on a clean worktree, rebased on a main that moved (no new check after a passed one
// when main gained only words or pr-watch's own files: never the tools' code); one fix session when it fails; then
// under the land lock (Stop now lets it finish) the item under work.md's Done with its commit and the commit's
// paragraph, both pushed to main under the ship lock the other runners push with; a change only under dev/ makes no
// release; its file in the queue folder (dev/queue/tools/, branch `queue`: queuedir.mjs) moves to done/ after
// the push (a part built: its new text replaces the file). Then the clone takes it: a fast-forward of the live folder, which waits while the clone is off main, has
// commits of its own or edits in the way; runner files changed: the runners restart; the board reloads by itself.
// Still failing, a clash with main (one in the board's version line alone settles itself: versionclash.ts) or a
// session that asks: the item goes under work.md's "Waiting for the maintainer" (pushed too, its file leaves the queue
// folder), its branch kept for a look. Each stage in state/tools-flight.json (run-queue.sh tools-flight), for the dev board's Tools In flight. Pure: the
// runner's world comes in as a LandWorld, the real one in toolsworld.mjs.
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { short } from './names.ts'
import { pushWait } from './push.ts'
import type { SessionEnd, SessionOpts } from './session.ts'
import { type ClashWorld, rebaseSettled } from './versionclash.ts'
import type { WaitsWorld } from './waits.ts'

export const CUT_WAIT = 1800                        // seconds before the check again after the network cut a fix
                                                    // session
export const EDIT_LOOK = 60                         // between two looks at a work.md being edited in the worktree
export const NAMED = 5                              // the files a reason names, at most

// Landed: the runners restart after their items (bash and node keep the code they started with); the runner's
// TypeScript reads the runner's state files the board's way (devboard/hooks/reader/, statefiles.ts). Paths from the
// tools root (the world says them so: git's --relative)
export const RUNNER_FILES = /^(run-queue\.sh|runner\/|board\/|usage\/|hooks\/|devboard\/hooks\/(reader\/|statefiles\.ts$))/

// Words only, never code: main gaining only these after a passed check lands with no new check (the pr-watch-dev
// session, 2026-10-08: one item checked five times in 14 min, each time a queue or spec commit landed on main). The
// world names only the tools' own files, so pr-watch's own commits (the app, WORK.md) never ask for a new check
export const NOTES = /^(work\.md$|specs\/|notes\/|mockups\/|memory\/|runner\/charter\.md$)/
export const notesOnly = (files: string[]) => files.every((f) => NOTES.test(f))

// What the live folder (the clone the runners run from) did when asked to take main: it waits, and why; or it moved,
// and the tools' files that changed (none when it held main already)
export type Live = { waits: string; moved: string[]; behind?: number }   // behind: main's commits it lacks

export type LandWorld = Pick<WaitsWorld, 'say' | 'sleep'> & ClashWorld & {
  t: string                                         // the tools root in the live folder: the clone's dev/
  wt: string                                        // the item's worktree: ../pr-watch-work/tools
  flight(args: string[]): void                      // run-queue.sh tools-flight <args>: the board's Tools In flight
  session(task: string, label: string, opts?: SessionOpts): Promise<SessionEnd>   // one Claude session in the worktree
  read(path: string): string                        // '' when none
  head(dir: string): string                         // the sha checked out there
  fetch(): void                                     // git fetch origin: main as GitHub has it
  branchNow(): string                               // the worktree's branch, '' when none
  checkoutBranch(branch: string): void              // the worktree on <branch>, made at its HEAD
  dirty(): string[]                                 // the worktree's files changed or new
  ahead(branch: string): number                     // its commits after main, 0 when it has none or is not there
  onMain(): boolean                                 // main (as last fetched) is under the worktree's HEAD
  check(log: string): boolean                       // devboard/check.sh --no-update in the worktree's tools, its output
                                                    // in <log>
  mainSha(): string                                 // main as last fetched
  hold(): void                                      // the land lock held (hold.ts)
  letGo(): void
  holdShip(): void                                  // the ship lock, the one every runner pushes under
  letGoShip(): void
  push(): boolean                                   // the worktree's HEAD pushed to main; false when it could not
  workTree(): boolean                               // the worktree, no branch, at main: for a work.md change alone
  workEdited(): boolean                             // work.md changed in the worktree, not committed
  toolsWork(args: string[]): boolean                // run-queue.sh tools-work <how> on the worktree's work.md <args>:
                                                    // false when it exits 1
  commitWork(message: string): boolean              // the worktree's work.md committed alone
  dropTop(): void                                   // the worktree's top commit taken back (a Done line main overtook)
  itemPath(item: string): string                    // the item's file in the queue folder, '' when it is not there
  partPath(item: string): string                    // where a build writes its item's whole new text (a part built)
  dropPart(item: string): void                      // that file removed
  queueDone(item: string, sha: string): boolean     // the item's file moved to done/ on the `queue` branch; false when
                                                    // it could not (said in queue.log)
  queuePart(item: string, file: string): boolean    // the item's file replaced by <file>'s text: a part built
  queueParked(item: string, why: string): boolean   // the item's file kept in parked/tools/ with <why> on the `queue` branch
  changedSince(sha: string): string[] | null        // the tools' files the worktree's HEAD changes from <sha>, a file
                                                    // moved: both its names; null when git fails
  firstAfter(from: string, to: string): string      // the first commit of <from>..<to>, '' when none
  subject(sha: string): string
  body(sha: string): string                         // its message after the title
  dropTree(branch: string): void                    // the worktree gone, and <branch> with it when named
  cleanTree(): void                                 // the worktree as its branch's last commit: a fix cut short left it
                                                    // half done (a rebase given up, files changed or new)
  keepLeft(): void                                  // a rebase there given up, what it has uncommitted committed on its
                                                    // branch
  deleteBranch(branch: string): void
  takeMain(): Live                                  // the live folder fast-forwarded to main, when nothing is in the way
  cloneWaits(why: string, behind: number): { since: string; told: boolean }   // state/live-wait.json written, its
                                                    // since (HH:MM) kept; told: pr-watch-dev heard this why already
  cloneTold(): void                                 // this why heard by pr-watch-dev
  cloneFree(): void                                 // state/live-wait.json removed: the clone has main
  tellDev(line: string): boolean                    // the line sent to the pr-watch-dev session; false when it did not go
  restart(): string                                 // run-queue.sh restart: each runner after its item; its line (who
                                                    // restarts, who stays stopped)
  restarting(): boolean                             // a runner still waits to restart (state/.restart-*)
}

// Whether the check passed, or why not; <clash>: a clash with main, which no fix session mends
export type Verified = { ok: true } | { ok: false; why: string; clash: boolean }

// The board's word for what failed, from the check's why ("devboard/check.sh failed (tests types)"): "tests, type check"
const FAILED_WORDS: Record<string, string> = { types: 'type check' }
export const failedWhat = (why: string) =>
  (/\(([^)]*)\)\s*$/.exec(why)?.[1] ?? '').split(/\s+/).filter(Boolean).map((c) => FAILED_WORDS[c] ?? c).join(', ') || 'check'

// The one fix session's task, word for word as the bash said it
export const fixPrompt = (t: string, wt: string, item: string, branch: string, why: string, log: string) =>
  `You are the tools runner's fix session (runner/tools-runner.sh); nobody is watching. The item "${item}" of the ` +
  `pr-watch dev tools' queue was built and committed in ${wt} (branch ${branch}), and the runner's own check failed ` +
  `there: ${why} (its output: ${log}). In ${wt} only: find why, fix it the way the build would have (the house rules ` +
  `of ${t}/runner/prompt-tools.md apply), run devboard/check.sh --no-update until it passes (foreground), and ` +
  "commit everything (amend, or one more commit; keep the first commit's message: it becomes the item's line under " +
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

// The first commit's message after its title, in one plain line, its trailers left out: the item's line under Done
export function summaryOf(body: string, subject: string) {
  const text = body.split('\n').filter((l) => !/^(co-authored-by|signed-off-by):/i.test(l)).join(' ')
    .replace(/\t/g, ' ').replace(/ {2,}/g, ' ').trim()
  return text || subject
}

// The branch, rebased on main when main moved, passes the check in its worktree. <passed>: the commit that passed
// the check before, '' when none: only words changed since then, no new check (git failed: checked)
export function verify(w: LandWorld, branch: string, log: string, passed = ''): Verified {
  if (w.branchNow() !== branch) w.checkoutBranch(branch)   // the session's top commit
  const dirty = w.dirty().slice(0, NAMED)
  if (dirty.length) return { ok: false, clash: false, why: `uncommitted changes in the worktree: ${dirty.join(' ')}` }
  if (w.ahead(branch) <= 0) return { ok: false, clash: false, why: `nothing was committed on ${branch}` }
  w.fetch()
  if (!w.onMain()) {
    const clash = rebaseSettled(w)                  // a clash in the board's version line alone settled
    const files = clash?.slice(0, NAMED).join(' ')
    if (clash) return { ok: false, clash: true, why: `it clashes with main (${files}): rebase it by hand` }
    w.say(`  rebased on main: ${short(w.head(w.wt))}`)
  }
  const since = passed ? w.changedSince(passed) : null
  if (since && notesOnly(since)) {
    w.say("  no new check: since it passed, main gained only words or pr-watch's own files")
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

// The worktree's HEAD pushed to main under the ship lock: true; false when main moved meanwhile (its HEAD is no
// fast-forward of main any more: rebase and check again). GitHub not reachable (VPN off, an outage): the push waits
// for it, 1, 2, 4, 8, then every 10 min, as the other runners' pushes (push.ts)
export function pushTools(w: LandWorld): boolean {
  w.holdShip()
  try {
    for (let tries = 1; ; tries++) {
      w.fetch()
      if (!w.onMain()) return false
      if (w.push()) return true
      const wait = pushWait(tries)
      if (tries === 1 || tries % 6 === 0) w.say(`  push failed (GitHub not reachable?): trying again every ${wait / 60} min`)
      w.sleep(wait)
    }
  } finally {
    w.letGoShip()
  }
}

// work.md in the worktree changed by tools-work <args> and committed alone; waits while someone edits it there.
// False when nothing was written, the commit failed, or no Queue item has the title
export function editWork(w: LandWorld, message: string, args: string[]): boolean {
  for (let waited = false; w.workEdited(); waited = true) {
    if (!waited) w.say('  work.md has an edit in progress in the worktree: waiting for it to be committed')
    w.sleep(EDIT_LOOK)
  }
  const found = w.toolsWork(args)
  if (!w.workEdited()) return false
  if (w.commitWork(message)) return found
  w.say('  work.md: the commit failed (see queue.log)')
  return false
}

// The checked item lands: its Done line committed on top of it, both pushed to main. The item's sha on main, '' when
// main moved meanwhile (the Done line taken back: rebase and check again)
export function landMain(w: LandWorld, item: string): string {
  const before = w.mainSha()
  const top = w.head(w.wt)
  const sha = short(top)
  const first = w.firstAfter(before, top) || top
  const file = w.itemPath(item)                     // the queue folder's file: its title and tag for the Done line
  const args = ['done', item, sha, summaryOf(w.body(first), w.subject(first)), ...(file ? [file] : [])]
  if (!editWork(w, `work.md: ${item} done (${sha})`, args)) {
    w.say(`  work.md: no Queue item "${item}": its Done line is there all the same`)
  }
  if (pushTools(w)) return sha
  if (w.head(w.wt) !== top) w.dropTop()
  return ''
}

// The pushed item leaves the queue folder: its file to done/ with its commit, or (a part built: the build wrote the new
// text to its part file) replaced by that text. A save that fails is said, never a stop: the item is picked again
export function queueAfter(w: LandWorld, item: string, sha: string) {
  const part = w.partPath(item)
  const replaced = !!w.read(part)
  const ok = replaced ? w.queuePart(item, part) : w.queueDone(item, sha)
  w.dropPart(item)
  if (!ok) w.say(`  the queue folder did not take "${item}" (see queue.log): it stays queued`)
}

// What waits before a landed item is live: runner files, every runner's restart after its item (in a tmux session of
// its own, so this runner never waits on itself); none marked (none runs, or each one runs was stopped by you): live at
// once, a runner started later runs the new files. Else nothing (the maintainer, 2026-10-07: the board is loaded from
// its folder, and Claude Code reloads it when its files change)
export function afterLive(w: LandWorld, changed: string[], flight = ['done']) {
  const board = changed.some((f) => f.startsWith('devboard/'))
  if (!changed.some((f) => RUNNER_FILES.test(f))) {
    w.flight([...flight, '--note', board ? 'the board reloads by itself' : 'live in the clone'])
    return
  }
  const said = w.restart()
  w.say(`  restart on the new files${said ? ` (${said})` : ''}`)
  const also = board ? '; the board reloads by itself' : ''
  if (!w.restarting()) return w.flight([...flight, '--note', `no runner to restart: each starts on the new files${also}`])
  w.flight(['live', ...flight.slice(1), '--note', `waits for the runners' restart, each after its item${also}`])
}

// The live folder takes main, and the board shows why when it cannot (state/live-wait.json: "Clone waits: <why> · N
// behind · since 14:23"); pr-watch-dev hears a new why once. The dev checkout fell 111 commits behind unseen, 2026-10-22
function takeNow(w: LandWorld): Live {
  const live = w.takeMain()
  if (!live.waits) {
    w.cloneFree()
    return live
  }
  const wait = w.cloneWaits(live.waits, live.behind ?? 0)
  if (!wait.told && w.tellDev(`Clone waits: ${live.waits} · ${live.behind ?? 0} behind · since ${wait.since}`)) w.cloneTold()
  return live
}

// A landed item: the live folder takes main now, or waits for it (the item stays Live, why in its note)
export function goesLive(w: LandWorld) {
  const live = takeNow(w)
  if (!live.waits) return afterLive(w, live.moved)
  w.say(`  the clone takes it later: ${live.waits}`)
  w.flight(['live', '--note', `waits: ${live.waits}`])
}

// At each pass: the live folder takes main once nothing is in the way any more (an item waiting for it goes live; the
// tools' files from another Mac come in too, and runner files among them restart the runners); an item that waited
// for the restart is live once no runner waits to restart
export function settleLive(w: LandWorld) {
  const live = takeNow(w)
  if (live.waits) return
  if (live.moved.length) return afterLive(w, live.moved, ['done', '--if', 'live'])
  if (!w.restarting()) w.flight(['done', '--if', 'live', '--note', 'the runners restarted on it'])
}

// The item parked with <why>: a file in the queue folder moves to parked/tools/ on the `queue` branch (main never moves);
// an old item with no file goes under work.md's "Waiting for the maintainer", pushed to main. Its branch kept for a
// look (what the session left uncommitted committed on it first), the worktree gone
export function parkItem(w: LandWorld, item: string, branch: string, why: string) {
  w.keepLeft()
  w.dropTree('')
  let kept = branch
  if (w.ahead(branch) === 0) {                      // nothing on it to look at
    w.deleteBranch(branch)
    kept = 'none'
  }
  w.say(`  parked "${item}": ${why}${kept === 'none' ? '' : ` (its branch: ${kept})`}`)
  w.flight(['clear'])
  const file = w.itemPath(item)                     // its text, for Waiting
  if (file) {
    const where = kept === 'none' ? '' : `; its branch: ${kept}`
    if (!w.queueParked(item, why + where)) w.say(`  the queue folder did not park "${item}" (see queue.log): it stays queued`)
    w.dropPart(item)
    w.dropTree('')
    return
  }
  for (let tries = 0; tries < 3; tries++) {         // main moved under the park: made again on it
    if (!w.workTree()) break
    if (!editWork(w, `work.md: parked ${item}`, ['park', item, why, kept])) {
      w.say(`  park: no item "${item}" in the queue folder or work.md`)
      break
    }
    if (pushTools(w)) break
  }
  w.dropPart(item)
  w.dropTree('')
}

// The runner's own check, one fix session when it fails (a fix that fails or does not make it pass gets one more, on
// Opus, high, unless it ran on Opus), then the landing; else parked
export async function land(w: LandWorld, item: string, branch: string) {
  const log = `${w.t}/sessions/tools-check-${branch.replace(/^tools\//, '')}.log`
  let last = false                                  // the fix session that ran was the last to try (an Opus one)
  for (let fixes = 0, passed = ''; ;) {
    w.flight(['check', '--note', "the runner's own check"])
    const v = verify(w, branch, log, passed)
    passed = v.ok ? w.head(w.wt) : ''
    if (v.ok) {
      w.flight(['merge', '--note', 'onto main, pushed'])
      w.hold()
      const sha = landMain(w, item)
      if (!sha) {                                   // main moved meanwhile: rebased, checked again unless only words
        w.letGo()
        continue
      }
      w.say(`  pushed ${sha} to main`)
      queueAfter(w, item, sha)
      w.dropTree(branch)
      goesLive(w)
      w.letGo()
      return
    }
    if (v.clash) return parkItem(w, item, branch, v.why)
    if (fixes >= 1 && last) return parkItem(w, item, branch, `${v.why} after a fix session (log: ${log})`)
    const retry = fixes >= 1                        // the first fix did not make it pass
    if (retry) w.cleanTree()
    fixes = 1
    w.flight(['check', '--note', `${retry ? 'one more fix session, on Opus' : 'a fix session'}: ${v.why}`, '--failed', failedWhat(v.why)])
    const task = fixPrompt(w.t, w.wt, item, branch, v.why, log)
    let end = await w.session(task, 'fix', { retry })
    last = retry || /opus/i.test(end.model)
    if (!last && !end.limited && !end.offline && !end.credit && !end.result.startsWith('READY')) {
      w.say('  the fix session did not finish: one more, on Opus, high')
      w.flight(['check', '--note', `one more fix session, on Opus: ${v.why}`, '--failed', failedWhat(v.why)])
      w.cleanTree()
      end = await w.session(task, 'fix', { retry: true })
      last = true
    }
    if (end.result.startsWith('READY')) continue
    if (end.result) return parkItem(w, item, branch, `the fix session says: ${said(end.result)}`)
    if (end.limited || end.offline || end.credit) {
      w.say(end.limited ? `  the usage limit stopped the fix session: the check ${end.limitWait.again}`
        : end.credit ? '  the API credit ran out in the fix session: the check again in 30 min'
        : '  the fix session was cut off (the network): the check again in 30 min')
      w.sleep(end.limited ? end.limitWait.seconds : CUT_WAIT)
      fixes = 0
      last = false
      continue
    }
    return parkItem(w, item, branch, 'the fix session did not finish (no result line)')
  }
}
