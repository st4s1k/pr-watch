// The waits before a Claude session starts, and between two looks (they were runner/common.sh's ready and nap): not
// while the maintainer paused the runners (the dev board's Pause), not while Stop now ends everything
// (control/stop.rs; a step that holds a lock goes on: it finishes first), not while the health check is
// red (run-queue.sh health-check; tmux pr-watch-health), not while a login failure waits for its probe (state/login-failed,
// login.ts), not while a ticket session waits for the Mac (macwait.ts). Pure: the runner's world comes in as a
// WaitsWorld, the real one in waitsworld.mjs.

import { loginWhy, type LoginWorld } from './login.ts'
import { holds, POLL, type Hold, type MacRead } from './macwait.ts'

export const LOOK = 30                              // seconds between two looks while a session may not start
export const NAP = 120                              // seconds between two looks of a loop that runs until Stop

// What a loop that runs until Stop needs (the tests job, the errors loop)
export type LoopWorld = {
  stopped(): boolean                                // the dev board's Stop, now or after the items
  paused(): boolean                                 // the dev board's Pause (the top one or its own)
  nap(seconds: number): void                        // sleeps; Stop ends it early
}

export type WaitsWorld = {
  stopped(): string                                 // the Stop's record (state/STOPPED), '' when none
  paused(): boolean                                 // held() says paused
  came(stop: string): boolean                       // stopped: a lane id, or STOPPED for the board's Stop ('': never)
  waiting?(why: string): void                       // this lane waits by a rule, with its words ('' ends it): control.ts's setWait
  red(): string | null                              // the health check: null when green, else its "red: <why>"
  login?: LoginWorld                                // state/login-failed and its probe (a made-up world may have none)
  macWaits(): MacRead                               // the ticket sessions that wait for the Mac, or why the read failed
  say(line: string): void                           // a queue.log line
  sleep(seconds: number): void
}

// The dev board's Stop now was pressed: the record's first line is "<time> now" (After the current items: "<time>
// after"); control/stop.rs reads it so too
export const PAUSED_WHY = 'paused by you: no Claude session starts until Resume'
export const STOP_WHY = 'Stop now pressed: no Claude session starts'
export const stopsNow = (stopped: string) => /^[^ ]* now$/.test(stopped.split('\n')[0] ?? '')

// Why no Claude session may start now, '' when one may; <held>: the lock this runner holds (hold.ts), so its sessions
// start while stopping now
export function whyNot(w: WaitsWorld, held: string) {
  if (stopsNow(w.stopped()) && !held) return STOP_WHY
  if (w.paused()) return PAUSED_WHY
  const red = w.red()
  if (red !== null) return `paused: ${red.replace(/^red: /, '')}; goes on by itself when green`
  return w.login ? loginWhy(w.login) : ''
}

// Returns once a Claude session may start: true; false when its stop came first (<file>: its lane id). Each new reason to wait
// is said once (a wait by a rule is also given to the runner's holds), and "resumed" once it ends. A ticket session that waits for the Mac holds every start, looked at every
// 10 s (macwait.ts), so this one change holds each item and each Claude session. <waitOnly>: the file ends a wait only,
// never a start that has none (a session of an item that goes on when its runner's STOP came). <over>: ends the wait too, at each look
export function ready(w: WaitsWorld, file: string, held: string, waitOnly = false, over?: () => boolean): boolean {
  let said = ''
  const h: Hold = { said: '' }
  for (;;) {
    if (over?.()) {                                 // <over>: the item the wait is for has ended meanwhile (a ship's fix session)
      w.waiting?.('')
      return false
    }
    if (w.came(file) && (said || h.said || !waitOnly)) {
      w.waiting?.('')
      return false
    }
    const why = whyNot(w, held)
    if (!why) {
      if (said) w.say('resumed: nothing paused, the health check is green')
      said = ''
      if (holds(w, h)) {
        w.waiting?.(h.said.replace(/^\s*holds: /, ''))
        w.sleep(POLL)
        continue
      }
      w.waiting?.('')
      return true
    }
    if (why !== said) {
      w.say(why)
      w.waiting?.(why === PAUSED_WHY || why === STOP_WHY ? '' : why)   // yours are holds of their own, not waits
    }
    said = why
    w.sleep(LOOK)
  }
}

// Sleeps <seconds>, 30 s at a time (a shorter nap, as long as it is); a stop ends it early (<stop>: a lane id, or
// STOPPED)
export function nap(w: Pick<WaitsWorld, 'came' | 'sleep'>, seconds: number, stop: string) {
  for (let n = Math.ceil(seconds / LOOK); n > 0 && !w.came(stop); n--) w.sleep(Math.min(LOOK, seconds))
}
