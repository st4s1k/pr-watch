// An item out of the queue (it was run-queue.sh's park): its file moves to dev/queue/parked/<lane>/ with the why, its
// build is kept at refs/parked/<slug>, and the queue goes on. The last shipped sha is main's head, so the next item
// moves onto it. Its move is made under the ship lock. Pure: the runner's world comes in as a ParkWorld, the real one in
// shipworld.mjs. The build loop calls this one; the ship and `run-queue.sh park` run Rust's copy
// (board-window/src/ship/park.rs): change both or neither.
import type { Doing } from './hold.ts'
import { short } from './names.ts'

export type ParkWorld = {
  fetch(): void                                     // git fetch origin in ../pr-watch, its SSH noise left out
  head(dir: string): string                         // the sha checked out in that folder
  shipped(sha: string): void                        // the last sha this runner put on main (its lane's shipped mark)
  hold(step: Doing): void                           // the ship lock held for that step (hold.ts)
  letGo(): void
  say(line: string): void                           // a queue.log line
  park: string                                      // the park folder
  subject(sha: string): string                      // its commit subject, '' when none
  markParked(slug: string, sha: string): void       // refs/parked/<slug>
  mainHead?(): string
  queueRetry(title: string, why: string): boolean   // the queued item <title> names: back at the top, marked Retry alone
  // the first of <names> that a queued item has, moved to parked/<lane>/ with <why> and <build>; null when none has
  queueParked(names: string[], why: string, build: string): { name: string; slug: string } | null
}

// <sha> (or '-': no build) parked with <why>. Its item: the one <title> names (the title its build started with, as
// the "start:" line said it), else the one <sha>'s subject names (a build may rename its item). False when no queued
// item has either name (said in queue.log; 2026-10-07: the bug runner stopped for 12 h on an item its build had renamed)
export function park(w: ParkWorld, sha: string, why: string, title: string): boolean {
  w.hold({ what: `park of ${short(sha)}`, next: `pushes the park of ${short(sha)}` })   // first: the wait for it can be long
  try {
    return parkHeld(w, sha, why, title)
  } finally {
    w.letGo()
  }
}

// The park, the ship lock held: the newest main fetched only now
function parkHeld(w: ParkWorld, sha: string, why: string, title: string): boolean {
  w.fetch()
  const built = sha !== '-'
  const names = [title, built ? w.subject(sha) : ''].filter(Boolean)   // none: it would name the first item
  const parked = names.length ? w.queueParked(names, why, short(sha)) : null
  if (!parked) {
    w.say(`  park: no queue item matches "${(names[0] ?? '').slice(0, 70)}"`)
    return false
  }
  if (built) w.markParked(parked.slug, sha)
  w.shipped(w.mainHead?.() ?? w.head(w.park))
  w.say(`  parked "${parked.name}": ${why} (dev/queue/parked; the queue goes on)`)
  return true
}

// The queued item <title> names goes back to the top marked "Retry alone: <why>" (the next build takes it alone), under
// the ship lock like a park. False when no queued item matches
export function retryAlone(w: ParkWorld, title: string, why: string): boolean {
  w.hold({ what: `retry of ${title.slice(0, 40)}`, next: 'puts the item back at the top' })
  try {
    w.fetch()
    if (!w.queueRetry(title, why)) {
      w.say(`  retry: no queue item matches "${title.slice(0, 70)}"`)
      return false
    }
    w.shipped(w.mainHead?.() ?? w.head(w.park))
    w.say(`  retry alone "${title}": ${why} (top of the queue, built alone next)`)
    return true
  } finally {
    w.letGo()
  }
}
