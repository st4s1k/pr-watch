// run-queue.sh fix <sha> <failing log>, by hand: one fix session on a commit whose full suite failed, in the fix folder;
// READY ships the fixed commit, then the runner's loop goes on. Pure: the runner's world comes in as a FixWorld, the
// real one from commands.mjs.
import { shown } from './names.ts'
import type { SessionEnd } from './session.ts'
import type { Shipped } from './ship.ts'

export type FixWorld = {
  fix: string                                       // the fix folder: ../pr-watch-work/fix (bugfix, testfix-fix)
  fixTree(sha: string): boolean                     // the fix folder clean at <sha>
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in ../pr-watch
  ship(sha: string): Promise<Shipped>               // ship.ts's
  loop(): Promise<number>                           // the runner's loop, its exit status
  say(line: string): void
}

export const suitePrompt = (sha: string, log: string, fix: string) => `The full test suite failed for commit ${sha} ` +
  '(log: ' + log + '). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read ' +
  `WORK.md's Rules for building. The commit is checked out in ${fix}: find the cause IN THIS CHANGE (a test of ` +
  'this item fails: read it, run it alone, make it pass for the right reason; do not blame the clock or the load ' +
  'without proof), fix it there, run the failing modules there (TEST_JOBS=4 tests/run.sh <modules>, foreground), ' +
  'amend the commit there. Never end your reply while something of yours runs. End with exactly one last line: ' +
  'READY <full commit sha> fix, or FAILED fix · <why>.'

// Its exit status: the loop's after a ship, 2 parked, 1 stopping
export async function fixByHand(w: FixWorld, sha: string, log: string): Promise<number> {
  w.fixTree(sha)
  const end = await w.session(suitePrompt(sha, log, shown(w.fix)), 'fix')
  if (!end.result.startsWith('READY')) {
    w.say('stopping: the fix session did not finish')
    return 1
  }
  const shipped = await w.ship(end.result.split(' ')[1] ?? '')
  return shipped === 'shipped' || shipped === 'held' ? w.loop() : shipped === 'parked' ? 2 : 1
}
