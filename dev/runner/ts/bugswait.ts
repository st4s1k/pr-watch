// The feature runner waits for the Bugs queue (the maintainer, 2026-10-26: "bugs are more important than new features
// btw", then "no release and new feature untill bug queue is empty"): no item starts and nothing is pushed or released
// while one bug waits. Only the feature runner asks; the bug, tests and tools runners never do. Pure: the world
// (bugswait.mjs) counts the item files in bugs/ on origin/queue, fetched fresh.

export type BugsWorld = {
  bugsQueued?(): number                             // the items in the Bugs queue now (not given: none)
  markBugs?(n: number): void                        // the count for the board's heading (state/.queue-bugs-wait; 0 removes it)
  waiting?(why: string): void                       // the runner's wait by a rule, in the holds ('' ends it)
  say(line: string): void
}

export const queued = (w: BugsWorld) => w.bugsQueued?.() ?? 0

// A look at the Bugs queue each pass: the count, said once when it turns from none to some ("waits: 8 bugs queued"),
// and once when it goes back to none; the board is told the count each look
export function bugsLook() {
  let waiting = false
  let was = 0
  return (w: BugsWorld) => {
    const n = queued(w)
    w.markBugs?.(n)
    if (n && !waiting) w.say(`waits: ${n} bugs queued`)
    if (!n && waiting) w.say('goes on: no bugs queued')
    if (n || was) w.waiting?.(n ? `waits: ${n} bugs queued` : '')   // each look: another wait may have cleared it
    was = n
    waiting = n > 0
    return n
  }
}
