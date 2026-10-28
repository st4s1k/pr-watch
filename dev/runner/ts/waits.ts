// The waits before a Claude session starts, and between two looks (they were runner/common.sh's ready and nap): not
// while the maintainer paused the runners (state/PAUSED, the dev board's Pause), not while Stop now ends everything
// (state/STOPPED, stop.ts; a step that holds a lock goes on: it finishes first), not while the health check is
// red (run-queue.sh health-check; tmux pr-watch-health), not while a login failure waits for its probe (state/login-failed,
// login.ts), not while a ticket session waits for the Mac (macwait.ts). Pure: the runner's world comes in as a
// WaitsWorld, the real one in waitsworld.mjs.

import { loginWhy, type LoginWorld } from './login.ts'
import { holds, POLL, type Hold, type MacWait } from './macwait.ts'

export const LOOK = 30                              // seconds between two looks while a session may not start
export const NAP = 120                              // seconds between two looks of a loop that runs until Stop

// What a loop that runs until Stop needs (the tests job, the errors loop)
export type LoopWorld = {
  stopped(): boolean                                // state/STOPPED: the dev board's Stop, now or after the items
  paused(): boolean                                 // state/PAUSED: the dev board's Pause
  nap(seconds: number): void                        // sleeps; Stop ends it early
}

export type WaitsWorld = {
  stopped(): string                                 // state/STOPPED, '' when none
  paused(): boolean                                 // state/PAUSED
  came(file: string): boolean                       // that file is there ('': never)
  red(): string | null                              // the health check: null when green, else its "red: <why>"
  login?: LoginWorld                                // state/login-failed and its probe (a made-up world may have none)
  macWaits(): MacWait[] | null                      // the ticket sessions that wait for the Mac; null: no such word
  say(line: string): void                           // a queue.log line
  sleep(seconds: number): void
}

// The dev board's Stop now was pressed: state/STOPPED's first line is "<time> now" (After the current items: "<time>
// after"); stop.ts reads it so too
export const stopsNow = (stopped: string) => /^[^ ]* now$/.test(stopped.split('\n')[0] ?? '')

// Why no Claude session may start now, '' when one may; <held>: the lock this runner holds (hold.ts), so its sessions
// start while stopping now
export function whyNot(w: WaitsWorld, held: string) {
  if (stopsNow(w.stopped()) && !held) return 'Stop now pressed: no Claude session starts'
  if (w.paused()) return 'paused by you: no Claude session starts until Resume'
  const red = w.red()
  if (red !== null) return `paused: ${red.replace(/^red: /, '')}; goes on by itself when green`
  return w.login ? loginWhy(w.login) : ''
}

// Returns once a Claude session may start: true; false when <file> came first (a loop's STOP). Each new reason to wait
// is said once, and "resumed" once it ends. A ticket session that waits for the Mac holds every start, looked at every
// 10 s (macwait.ts), so this one change holds each item and each Claude session. <waitOnly>: the file ends a wait only,
// never a start that has none (a session of an item that goes on when its runner's STOP came)
export function ready(w: WaitsWorld, file: string, held: string, waitOnly = false): boolean {
  let said = ''
  const h: Hold = { said: '' }
  for (;;) {
    if (w.came(file) && (said || h.said || !waitOnly)) return false
    const why = whyNot(w, held)
    if (!why) {
      if (said) w.say('resumed: nothing paused, the health check is green')
      said = ''
      if (holds(w, h)) {
        w.sleep(POLL)
        continue
      }
      return true
    }
    if (why !== said) w.say(why)
    said = why
    w.sleep(LOOK)
  }
}

// Sleeps <seconds>, 30 s at a time (a shorter nap, as long as it is); <file> ends it early (a loop's STOP, or
// state/STOPPED)
export function nap(w: Pick<WaitsWorld, 'came' | 'sleep'>, seconds: number, file: string) {
  for (let n = Math.ceil(seconds / LOOK); n > 0 && !w.came(file); n--) w.sleep(Math.min(LOOK, seconds))
}
