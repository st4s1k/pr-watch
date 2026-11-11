// Only one Mac's runners build at a time (the maintainer, 2026-10-13: "Lock on origin", for two Macs that both run
// the runners: they would build the same items and clash on push). Before each build a runner takes refs/runner/lock
// on origin: a commit whose message is "<host> <time taken>", pushed with a lease on the value it read, so of two
// pushes only one wins. The health loop renews it every 5 min while a runner runs (the commit's own time is the
// renewal), and lets it go once none runs; Stop lets it go too. A lock not renewed for 30 min is free. Held by another
// Mac: no build starts, said with its host and since when, tried again every 5 min (pass.ts). No network: the lock
// held is kept and no new build starts until it is renewed. What it found: state/origin-lock.json (the board's top
// line, run-queue.sh status). Pure: the world comes in as an OriginLockWorld, the real one in originlockworld.mjs.
import { lockWords } from '../../devboard/hooks/reader/originlock.ts'
import type { OriginLockFile } from '../../devboard/hooks/statefiles.ts'

export const RENEW = 300                            // seconds between two renewals
export const FREE = 1800                            // seconds after which a lock not renewed is free
const TRIES = 3                                     // reads and pushes when another runner's push came first

// The lock on origin: its commit, who took it and when (its message), when it was last renewed (the commit's time)
export type Lock = { sha: string; host: string; since: string; at: number }

export type OriginLockWorld = {
  host: string                                      // this Mac's name
  read(): Lock | null | undefined                   // origin's lock: null when there is none, undefined when origin
                                                    // cannot be reached
  push(old: string, message: string, at: number): boolean   // a new lock commit of time <at> pushed, with a lease on
                                                    // <old> ('': none there)
  drop(old: string): boolean                        // the lock removed from origin, with a lease on <old>
  state(): OriginLockFile | null                    // state/origin-lock.json
  save(s: OriginLockFile | null): void              // written; null: removed
  now(): number                                     // seconds since 1970
}

export const utc = (seconds: number) => new Date(seconds * 1000).toISOString().replace(/\.\d+Z$/, 'Z')

// Origin not reached: the lock this Mac holds is kept, marked; its words
function offline(w: OriginLockWorld) {
  const was = w.state()
  const s = was?.mine ? { ...was, offline: true } : { host: '', since: '', mine: false, renewed: 0, offline: true }
  w.save(s)
  return lockWords(s, new Date(w.now() * 1000))
}

// Before a build: the lock taken or renewed; '' when this Mac holds it, else why no build starts (said in queue.log
// and on the board). Its own lock renewed less than 5 min ago is not pushed again (three runners ask on one Mac)
export function take(w: OriginLockWorld): string {
  for (let n = 0; n < TRIES; n++) {
    const lock = w.read()
    if (lock === undefined) return offline(w)
    const now = w.now()
    const mine = lock?.host === w.host
    if (lock && !mine && now - lock.at < FREE) {
      const s = { host: lock.host, since: lock.since, mine: false, renewed: lock.at, offline: false }
      w.save(s)
      return lockWords(s, new Date(now * 1000))
    }
    const since = mine ? lock!.since : utc(now)
    if (mine && now - lock!.at < RENEW) {
      w.save({ host: w.host, since, mine: true, renewed: lock!.at, offline: false })
      return ''
    }
    if (w.push(lock?.sha ?? '', `${w.host} ${since}`, now)) {
      w.save({ host: w.host, since, mine: true, renewed: now, offline: false })
      return ''
    }
  }
  return offline(w)                                 // pushes that kept failing: read as not reached
}

// Every 30 s (the health loop): the lock this Mac holds renewed every 5 min while <running> (a runner runs), and at
// once after a renewal that did not reach origin; no runner runs: let go
export function keepLock(w: OriginLockWorld, running: boolean) {
  const s = w.state()
  if (!s) return
  if (!running) return letGo(w)
  if (s.mine && (s.offline || w.now() - s.renewed >= RENEW)) take(w)
}

// Stop (Rust: board-window/src/control/stopworld.rs's free_origin, until the fourth slice: change both or neither), or no
// runner runs: this Mac's lock removed from origin (another Mac's is left), and the state file gone. Not
// reached: it is free after 30 min all the same
export function letGo(w: OriginLockWorld) {
  const lock = w.read()
  if (lock && lock.host === w.host) w.drop(lock.sha)
  w.save(null)
}
