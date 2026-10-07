// An item out of the queue (it was run-queue.sh's park): under WORK.md's "Waiting for the maintainer" (runner/park.py:
// its text in parked/<slug>.item, its build at refs/parked/<slug>), so the queue goes on. The queue changes in the
// item's base (the inbox, the groom, the skills) go to main with it; the last shipped sha is that main, so the next
// item moves onto it. Done in its own folder (../pr-watch-park, the bug runner's ../pr-watch-park-bugs), its push under
// the ship lock. Pure: the runner's world comes in as a ParkWorld, the real one from cli.mjs (shipworld.mjs).
import type { PushWorld } from './push.ts'
import { short } from './names.ts'

// The commits of an item's base that go to main with its park, by their subject's start
export const KEPT = ['WORK.md: queued', 'WORK.md: groomed', 'Skills: edits from other sessions']

export type Commit = { sha: string; subject: string }

export type ParkWorld = Pick<PushWorld, 'fetch' | 'head' | 'shipped' | 'hold' | 'letGo' | 'say'> & {
  park: string                                      // the park folder
  subject(sha: string): string                      // its commit subject, '' when none
  parkTree(): boolean                               // the park folder clean at origin/main (a worktree of ../pr-watch)
  baseCommits(sha: string): Commit[]                // origin/main..<sha>, oldest first
  keep(sha: string): boolean                        // that commit picked in the park folder (or there already); false:
                                                    // it clashed, given up
  parkItem(subject: string, why: string, build: string): { name: string; slug: string } | null   // park.py: the item
                                                    // that <subject> names moved; null when none matches
  markParked(slug: string, sha: string): void       // refs/parked/<slug>
  commitParked(name: string): boolean               // WORK.md committed in the park folder and pushed to main
}

// <sha> (or '-': no build) parked with <why>; its item named by <title>, else by <sha>'s subject. False when it
// could not (said in queue.log)
export function park(w: ParkWorld, sha: string, why: string, title: string): boolean {
  w.fetch()
  const built = sha !== '-'
  const subject = title || (built ? w.subject(sha) : '')
  if (!w.parkTree()) {
    w.say('  park: no worktree')
    return false
  }
  for (const c of built ? w.baseCommits(sha) : []) {
    if (!KEPT.some((k) => c.subject.startsWith(k)) || w.keep(c.sha)) continue
    w.say(`  park: could not keep ${`${short(c.sha)} ${c.subject}`.slice(0, 70)}`)
  }
  const item = subject ? w.parkItem(subject, why, short(sha)) : null   // no subject would name the first item
  if (!item) {
    w.say(`  park: no queue item matches "${subject.slice(0, 70)}"`)
    return false
  }
  if (built) w.markParked(item.slug, sha)
  w.hold()
  const pushed = w.commitParked(item.name)
  w.letGo()
  if (!pushed) {
    w.say('  park: the push failed')
    return false
  }
  w.shipped(w.head(w.park))
  w.say(`  parked "${item.name}": ${why} (Waiting for the maintainer; the queue goes on)`)
  return true
}
