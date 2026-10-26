// A built item pushed to main and released (it was run-queue.sh's push_only and push_and_release), and a queue change
// pushed alone before the next build (buildloop.ts): under the ship lock, so the two runners and a doctor's push take
// turns; replayed over main first when main got a release or the other runner's item since the item's base
// (../pr-watch-work/ship, never ../pr-watch-work/test, where the tests job runs). No network, VPN off or GitHub down: the push
// waits for it (1, 2, 4, 8, then every 10 min), replayed again over main each time main moved meanwhile. Pure: the
// runner's world comes in as a PushWorld, the real one in shipworld.mjs.
import type { Doing } from './hold.ts'
import { short } from './names.ts'
import { replay, type RebaseWorld } from './rebase.ts'
import { bigger, LANE_KIND, releaseCut, type ReleaseWorld } from './release.ts'

export const MAIN = 'origin/main'
const RELEASING = ['', 'bugs']                        // the lanes whose push is released at once (the maintainer, 2026-10-23)

export type PushWorld = RebaseWorld & ReleaseWorld & {
  lane: string                                      // '' (the queue), bugs, testfix: which runner pushes
  ship: string                                      // ../pr-watch-work/ship, where a push is replayed over a release
  shipTree(): void                                  // that folder there and clean
  push(sha: string): boolean                        // git push origin <sha>:main
  shipped(sha: string): void                        // the last sha this runner put on main (state/.shipped)
  hold(step: Doing): void                           // the ship lock held for that step (hold.ts); its sessions start
                                                    // while stopping now
  letGo(): void
}

// Seconds before the next push after <tries> failed: 1, 2, 4, 8 min, then every 10 min
export const pushWait = (tries: number) => Math.min(60 * 2 ** Math.min(tries - 1, 4), 600)

// <sha> replayed over main in ../pr-watch-work/ship when main moved (its commits after <from>; '': all those not on
// main): the sha on top of main, '' when it could not (said in queue.log)
async function overMain(w: PushWorld, sha: string, from: string): Promise<string> {
  for (let tries = 0; !w.isAncestor(MAIN, sha); tries++) {   // main may move again while a session settles a clash
    if (tries === 3) {
      w.say(`  main moved under ${short(sha)} again and again: stopping (rebase by hand)`)
      return ''
    }
    if (tries) w.fetch()
    w.shipTree()
    const moved = await replay(w, w.ship, sha, MAIN, from)
    if (!moved) {
      w.say(`  main moved under ${short(sha)}: stopping (rebase by hand)`)
      return ''
    }
    w.say(`  ${short(sha)} replayed over main: ${short(moved)}`)
    sha = moved
    from = ''                                       // replayed: only its own commits are off main now
  }
  return sha
}

// <sha> pushed to main, replayed over it first when main moved, and again each time main moved while the push waited
// (2026-10-14: main moved during 5 h without the network, and the lane stopped once it came back): the sha pushed, ''
// when it could not
async function toMain(w: PushWorld, sha: string, from: string): Promise<string> {
  w.fetch()
  for (let tries = 1; ; tries++) {
    const over = await overMain(w, sha, from)
    if (!over) return ''
    if (over !== sha) from = ''                     // replayed: only its own commits are off main now
    sha = over
    if (w.push(sha)) return sha
    const wait = pushWait(tries)
    if (tries === 1 || tries % 6 === 0) w.say(`  push failed (GitHub not reachable?): trying again every ${wait / 60} min`)
    w.sleep(wait)
    w.fetch()
  }
}

// <sha> pushed to main, replayed over it first when main moved; false when it could not (said in queue.log)
export async function pushOnly(w: PushWorld, sha: string): Promise<boolean> {
  const pushed = await toMain(w, sha, '')
  if (!pushed) return false
  w.shipped(pushed)
  w.say(`  pushed ${short(pushed)} to main`)
  return true
}

// A queue change, the one commit <sha> on <from>, pushed to main alone under the ship lock, replayed over main when it
// moved: not released, and not this runner's last shipped item. The sha on main, '' when it could not
export async function pushQueueChange(w: PushWorld, sha: string, from: string): Promise<string> {
  w.hold({ what: 'queue change', then: 'pushes the queue change' })
  try {
    const pushed = await toMain(w, sha, from)
    if (pushed) w.say(`  pushed the queue change to main: ${short(pushed)}`)   // not an item's push for the board
    return pushed
  } finally {
    w.letGo()
  }
}

// Under the ship lock: <sha> pushed, then main released (a Queue or Bugs item; a test fix only pushes); false when the push could not land
export async function pushAndRelease(w: PushWorld, sha: string): Promise<boolean> {
  w.hold({ what: `push and release of ${short(sha)}`, then: `pushes ${short(sha)} and releases` })
  try {
    const pushed = await pushOnly(w, sha)
    if (!pushed) return false
    if (RELEASING.includes(w.lane)) {                 // a test fix goes out with the next release (or the watchdog's cut)
      w.keepKind(bigger(w.kindLeft(), LANE_KIND[w.lane] ?? ''))   // the lane's bump, kept until a cut lands
      releaseCut(w)
    }
    return true
  } finally {
    w.letGo()
  }
}

// Under the ship lock: main's head released, once more (a release that failed, its cause fixed by the watchdog's
// doctor); said in queue.log either way
export function releaseAgain(w: PushWorld) {
  w.hold({ what: 'release again', then: 'releases main again' })
  try {
    releaseCut(w)
  } finally {
    w.letGo()
  }
}
