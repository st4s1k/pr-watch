// What the build loop does at each pass (buildloop.ts; the tools loop has its Rust twin, board-window/src/loops/pass.rs:
// change both or neither): STOP ends it after its item, the
// usage gate holds new builds, so does the lock on origin while another Mac holds it (control/originlock.rs), an empty list is said once and looked at again, an item that does not move stops it.
// Pure: the runner's world comes in as a PassWorld (the real one: waitsworld.mjs's passWorld).
import { hm, plusMinutes } from '../../devboard/hooks/reader/clock.ts'
import { LOOK, nap, type WaitsWorld } from './waits.ts'

export const GATE_WAIT = 1800                       // seconds before the usage gate is asked again
export const IDLE_WAIT = 300                        // before an empty list is looked at again
export const BETWEEN = 30                           // between two items
export const MOST_TRIES = 2                         // builds of one item before the runner stops
export const LOCK_WAIT = 300                        // before the lock on origin is tried again

// How a loop ended: STOP (the maintainer's), its queue done, or stopping (said why; the watchdog looks)
export type LoopEnd = 'stopped' | 'done' | 'stopping'

export type PassWorld = WaitsWorld & {
  stop: string                                      // its lane id: it ends after its item when that lane is stopped
  unstop(): void                                    // that stop gone
  gate(): boolean                                   // run-queue.sh usage --gate: false while builds wait
  room(): string                                    // the room time in the gate's last note ("11:31", "Thu 14:20"; '' none)
  now(): Date
  gateFile(): string                               // state/gate.json as it reads now ('' with none): a change ends the gate's wait
  lock(): string                                    // the lock on origin taken (the tool origin-lock take): '' when this
                                                    // Mac holds it, else why no build starts
  idle(): boolean                                   // its idle mark (state/.bugs-idle, .tools-idle): the empty list said
  setIdle(on: boolean): void
  pauseHere(item: string): boolean                  // pauseat.ts: <item> is the one marked "pause here": paused before it
  code(): string                                    // its code as one stamp: it changes when a file does (codestamp.mjs)
  restartMe(): void                                   // asks for the restart: its mark, its STOP file, the wait that starts it (askRestart in control.ts)
}

export const NEW_CODE = 'its code changed: it starts again on the new files'

// The stop came: said with <words>, the stop gone
export function stopped(w: PassWorld, words: string): LoopEnd {
  w.say(words)
  w.unstop()
  return 'stopped'
}

// The wait before the gate is asked again: until a minute after the room time its note gave (the board's lanes.ts
// roomAt reads the same notes), never over 30 min, never under one look; no time, or one over 30 min away: 30 min. The
// maintainer, 2026-10-20: "room about 11:31" shown at 11:51 while paused: the gate said 11:31, the runner slept to 12:01.
// <at>: when the wait ends, said as "about 11:32"; '' for the 30 min
export function gateSleep(room: string, now: Date): { seconds: number, at: string } {
  const m = /^(?:(\w+) )?(\d\d):(\d\d)$/.exec(room)
  const day = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'].indexOf(m?.[1] ?? '')
  if (!m || (m[1] && day < 0)) return { seconds: GATE_WAIT, at: '' }
  const end = new Date(now.getFullYear(), now.getMonth(), now.getDate(), +m[2]!, +m[3]! + 1)
  if (m[1]) end.setDate(end.getDate() + ((day - now.getDay() + 7) % 7))
  const seconds = (end.getTime() - now.getTime()) / 1000
  if (seconds > GATE_WAIT) return { seconds: GATE_WAIT, at: '' }
  const wait = Math.max(seconds, LOOK)
  return { seconds: wait, at: hm(plusMinutes(now, wait / 60)) }
}

// The usage gate is closed: said, then until the gate's room time (or 30 min), ended early by a STOP or by a change to
// the gate itself (the board's Gate box: switched off, more points), looked at every LOOK seconds. The maintainer,
// 2026-10-09: "why didn't it unpause as soon as I disabled the gate? check all runners for that bug": the bug runner
// waited out its 30 min with the gate off
export function gateWait(w: PassWorld) {
  const { seconds, at } = gateSleep(w.room(), w.now())
  const why = `paused by the usage gate; looking again ${at ? 'about ' + at : 'in 30 min'}, or as soon as the gate changes`
  w.say(why)
  w.waiting?.(why)                                  // a wait by a rule, in the holds
  const was = w.gateFile()
  let now = was
  for (let n = Math.ceil(seconds / LOOK); n > 0 && !w.came(w.stop) && now === was; n--) {
    w.sleep(LOOK)
    now = w.gateFile()
  }
  w.waiting?.('')
  if (w.came(w.stop)) w.say(STOP_WAIT)
  else if (now !== was) w.say('gate changed: going on')
  else w.say('gate open: going on')                       // the wait ran out: the board ends the pause here
}

// A VIP item goes past the gate: when the gate is shut it says so, so the board keeps the pause on the first item that is not
// VIP ("gate open/changed: going on" ended the pause, and no line said the gate was still shut). <agy>: the lane runs on
// Antigravity, which has no gate
export function vipPastGate(w: PassWorld, vip: { title: string } | null, agy: boolean) {
  if (vip && !agy && !w.gate()) w.say(`VIP "${vip.title}" builds past the shut usage gate`)
}

export const STOP_WAIT = 'STOP file: the wait ends'

// A wait of <seconds> that its STOP file ends within LOOK seconds, saying so (the lock's and the empty list's wait)
export function napStop(w: PassWorld, seconds: number, stir?: () => boolean) {
  for (let n = Math.ceil(seconds / LOOK); n > 0 && !w.came(w.stop) && !stir?.(); n--) w.sleep(Math.min(LOOK, seconds))   // stir: a VIP mark ends it too
  if (w.came(w.stop)) w.say(STOP_WAIT)
}

// The lock on origin before each build: take() is false while another Mac holds it or origin is not reached, said
// once until the words change; "goes on" said once it is this Mac's again. wait(): 5 min, a STOP ends it early
export function lockGate() {
  let said = ''
  return {
    take: (w: PassWorld) => {
      const why = w.lock()
      if (why && why !== said) w.say(why)
      if (!why && said) w.say('the lock on origin is this Mac\'s: builds go on')
      said = why
      return !why
    },
    wait: (w: PassWorld) => napStop(w, LOCK_WAIT),
  }
}

// Its code changed since <code> (the stamp at the loop's start), between two items: said, the restart asked, true.
// One that was stopped stays stopped (the STOP file there: the loop ends on it); the stamp is looked at, never mid-item
export function newCode(w: PassWorld, code: string): boolean {
  if (w.came(w.stop) || w.code() === code) return false
  w.say(NEW_CODE)
  w.restartMe()
  return true
}

// Nothing to build: <words> said once until there is, then 5 min; true when its code changed meanwhile (restart asked)
export function idleWait(w: PassWorld, words: string, code: string): boolean {
  if (!w.idle()) w.say(words)
  w.setIdle(true)
  napStop(w, IDLE_WAIT)
  return newCode(w, code)
}

// The builds of one item in a row: stuck once it was built twice and comes a third time; a build cut off is not a try.
// Counted by what the item leaves changed when it moves (inbox.ts's stateOf), not its title: an
// item built in parts keeps its title, so each part counts from 1 again (2026-10-08: the one-look item, parts 1 and 2
// shipped, stopped the runner as "no progress"); one that does not change still stops before its third build
export function tries() {
  let last = ''
  let count = 0
  return {
    stuck: (text: string) => {
      count = text === last ? count + 1 : 1
      last = text
      return count > MOST_TRIES
    },
    again: () => {
      count--
    },
  }
}
