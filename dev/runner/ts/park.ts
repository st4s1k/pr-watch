// An item out of the queue (it was run-queue.sh's park): under WORK.md's "Waiting for the maintainer" (parkitem.ts:
// its text in parked/<slug>.item, its build at refs/parked/<slug>), so the queue goes on. The queue changes in the
// item's base (the inbox, the groom, the skills) go to main with it; the last shipped sha is that main, so the next
// item moves onto it. Done in its own folder (../pr-watch-work/park, the bug runner's park-bugs, the tests runner's
// park-testfix), its push under the ship lock. Pure: the runner's world comes in as a ParkWorld, the real one in shipworld.mjs.
import type { PushWorld } from './push.ts'
import { short } from './names.ts'

// The commits of an item's base that go to main with its park, by their subject's start
export const KEPT = ['WORK.md: queued', 'WORK.md: groomed', 'tests-work.md: queued', 'tests-work.md: groomed',
  'Skills: edits from other sessions']

export type Commit = { sha: string; subject: string }

export type ParkWorld = Pick<PushWorld, 'fetch' | 'head' | 'shipped' | 'hold' | 'letGo' | 'say'> & {
  park: string                                      // the park folder
  subject(sha: string): string                      // its commit subject, '' when none
  parkTree(): boolean                               // the park folder clean at origin/main (a worktree of ../pr-watch)
  baseCommits(sha: string): Commit[]                // origin/main..<sha>, oldest first
  keep(sha: string): boolean                        // that commit picked in the park folder (or there already); false:
                                                    // it clashed, given up
  // parkitem.mjs: the item that <subject> names moved; null when none matches. <anyway>: none matching, <subject> itself
  // goes under Waiting for the maintainer and nothing leaves the queue
  parkItem(subject: string, why: string, build: string, anyway: boolean): { name: string; slug: string } | null
  markParked(slug: string, sha: string): void       // refs/parked/<slug>
  commitParked(name: string): boolean               // WORK.md committed in the park folder and pushed to main
  mainHead?(): string
  queueParked?(names: string[], why: string, build: string): { name: string; slug: string } | null
}

// <sha> (or '-': no build) parked with <why>. Its item: the one <title> names (the title its build started with, as
// the "start:" line said it), else the one <sha>'s subject names (a build may rename its item). A build with a title
// whose item is not found either way is parked under that title anyway, nothing leaving the queue, so the runner goes
// on (2026-10-07: the bug runner stopped for 12 h on an item its build had renamed); with no title (a park by hand)
// it is not. False when it could not (said in queue.log)
export function park(w: ParkWorld, sha: string, why: string, title: string): boolean {
  w.hold({ what: `park of ${short(sha)}`, then: `pushes the park of ${short(sha)}` })   // first: the wait for it can be long
  try {
    return parkHeld(w, sha, why, title)
  } finally {
    w.letGo()
  }
}

// The park, the ship lock held: the newest main fetched only now, so the push cannot be refused for main having moved
function parkHeld(w: ParkWorld, sha: string, why: string, title: string): boolean {
  w.fetch()
  const built = sha !== '-'
  const names = [title, built ? w.subject(sha) : ''].filter(Boolean)   // none: it would name the first item
  const first = names[0] ?? ''
  const none = `  park: no queue item matches "${first.slice(0, 70)}"`
  if (w.queueParked) {
    const parked = names.length ? w.queueParked(names, why, short(sha)) : null
    if (!parked) {
      w.say(none)
      return false
    }
    if (built) w.markParked(parked.slug, sha)
    w.shipped(w.mainHead?.() ?? w.head(w.park))
    w.say(`  parked "${parked.name}": ${why} (dev/queue/parked; the queue goes on)`)
    return true
  }
  if (!w.parkTree()) {
    w.say('  park: no worktree')
    return false
  }
  for (const c of built ? w.baseCommits(sha) : []) {
    if (!KEPT.some((k) => c.subject.startsWith(k)) || w.keep(c.sha)) continue
    w.say(`  park: could not keep ${`${short(c.sha)} ${c.subject}`.slice(0, 70)}`)
  }
  let item: ReturnType<ParkWorld['parkItem']> = null
  for (const name of names) item ??= w.parkItem(name, why, short(sha), false)
  if (!item && built && title) {
    item = w.parkItem(first, why, short(sha), true)
    if (item) w.say(`${none}: parked under that title, nothing leaves the queue`)
  }
  if (!item) {
    w.say(none)
    return false
  }
  if (built) w.markParked(item.slug, sha)
  const pushed = w.commitParked(item.name)
  if (!pushed) {
    w.say('  park: the push failed')
    return false
  }
  w.shipped(w.head(w.park))
  w.say(`  parked "${item.name}": ${why} (Waiting for the maintainer; the queue goes on)`)
  return true
}
