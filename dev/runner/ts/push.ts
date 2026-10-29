// A built item pushed to main and released (it was run-queue.sh's push_only and push_and_release): under the ship
// lock, so the two runners and a doctor's push take turns; replayed over main first when main got a release or the
// other runner's item since the item's base (../pr-watch-work/ship, never ../pr-watch-work/test, where the tests job
// runs). No network, VPN off or GitHub down: the push waits for it (1, 2, 4, 8, then every 10 min),
// replayed again over main each time main moved meanwhile. Pure: the runner's world comes in as a PushWorld, the real
// one in shipworld.mjs.
import type { Doing } from './hold.ts'
import { laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { short } from './names.ts'
import { replay, type RebaseWorld } from './rebase.ts'
import { bigger, LANE_KIND, releaseCut, type ReleaseWorld } from './release.ts'

export const MAIN = 'origin/main'
const RELEASING = [laneBy('id', 'app')!.env, laneBy('id', 'bugs')!.env]   // the lanes (LANE=) whose push is released at once (the maintainer, 2026-10-23)
const RUST = laneBy('id', 'rust')!.env
const SWITCH = /rust.switch/i                      // the one Rust item that releases (the maintainer, 2026-10-30: "No releases")

// Whether a push of <title> is released: the app's and bugs' always; a Rust piece only at the switch
export const releases = (lane: string, title = '') => RELEASING.includes(lane) || (lane === RUST && SWITCH.test(title))

export type PushWorld = RebaseWorld & ReleaseWorld & {
  lane: string                                      // '' (the queue), bugs, testfix: which runner pushes
  ship: string                                      // ../pr-watch-work/ship, where a push is replayed over a release
  shipTree(): void                                  // that folder there and clean
  push(sha: string): boolean                        // git push origin <sha>:main
  shipped(sha: string): void                        // the last sha this runner put on main (its lane's shipped mark, state/lane-<lane>.json)
  hold(step: Doing): void                           // the ship lock held for that step (hold.ts); its sessions start
                                                    // while stopping now
  letGo(): void
}

// Seconds before the next push after <tries> failed: 1, 2, 4, 8 min, then every 10 min
export const pushWait = (tries: number) => Math.min(60 * 2 ** Math.min(tries - 1, 4), 600)

// <sha> replayed over main in ../pr-watch-work/ship when main moved (all its commits not on main): the sha on top of
// main, '' when it could not (said in queue.log)
async function overMain(w: PushWorld, sha: string): Promise<string> {
  for (let tries = 0; !w.isAncestor(MAIN, sha); tries++) {   // main may move again while a session settles a clash
    if (tries === 3) {
      w.say(`  main moved under ${short(sha)} again and again: stopping (rebase by hand)`)
      return ''
    }
    if (tries) w.fetch()
    w.shipTree()
    const moved = await replay(w, w.ship, sha, MAIN, '')
    if (!moved) {
      w.say(`  main moved under ${short(sha)}: stopping (rebase by hand)`)
      return ''
    }
    w.say(`  ${short(sha)} replayed over main: ${short(moved)}`)
    sha = moved
  }
  return sha
}

// <sha> pushed to main, replayed over it first when main moved, and again each time main moved while the push waited
// (2026-10-14: main moved during 5 h without the network, and the lane stopped once it came back): the sha pushed, ''
// when it could not
async function toMain(w: PushWorld, sha: string): Promise<string> {
  w.fetch()
  for (let tries = 1; ; tries++) {
    const over = await overMain(w, sha)
    if (!over) return ''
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
  const pushed = await toMain(w, sha)
  if (!pushed) return false
  w.shipped(pushed)
  w.say(`  pushed ${short(pushed)} to main`)
  return true
}

// Under the ship lock: <sha> pushed, then main released (a Queue or Bugs item; a test fix only pushes); false when the push could not land
export async function pushAndRelease(w: PushWorld, sha: string, title = ''): Promise<boolean> {
  w.hold({ what: `push and release of ${short(sha)}`, next: `pushes ${short(sha)} and releases` })
  try {
    const pushed = await pushOnly(w, sha)
    if (!pushed) return false
    if (releases(w.lane, title)) {                   // a test fix goes out with the next release (or the watchdog's cut)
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
  w.hold({ what: 'release again', next: 'releases main again' })
  try {
    releaseCut(w)
  } finally {
    w.letGo()
  }
}
