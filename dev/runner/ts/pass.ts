// What the two build loops do alike at each pass (buildloop.ts, toolsloop.ts): STOP ends them after their item, the
// usage gate holds new builds, so does the lock on origin while another Mac holds it (originlock.ts), an empty list is said once and looked at again, an item that does not move stops them.
// Pure: the runner's world comes in as a PassWorld (the real one: waitsworld.mjs's passWorld).
import { LOOK, nap, type WaitsWorld } from './waits.ts'

export const GATE_WAIT = 1800                       // seconds before the usage gate is asked again
export const IDLE_WAIT = 300                        // before an empty list is looked at again
export const BETWEEN = 30                           // between two items
export const MOST_TRIES = 2                         // builds of one item before the runner stops
export const LOCK_WAIT = 300                        // before the lock on origin is tried again

// How a loop ended: STOP (the maintainer's), its queue done, or stopping (said why; the watchdog looks)
export type LoopEnd = 'stopped' | 'done' | 'stopping'

export type PassWorld = WaitsWorld & {
  stop: string                                      // its STOP file: it ends after its item
  unstop(): void                                    // that file gone
  gate(): boolean                                   // usage/usage.py --gate: false while builds wait
  gateFile(): string                                // state/gate.json as it reads now ('' with none): a change ends the gate's wait
  lock(): string                                    // the lock on origin taken (originlock.ts's take): '' when this
                                                    // Mac holds it, else why no build starts
  idle(): boolean                                   // its idle mark (state/.bugs-idle, .tools-idle): the empty list said
  setIdle(on: boolean): void
  pauseHere(item: string): boolean                  // pauseat.ts: <item> is the one marked "pause here": paused before it
}

// STOP came: said with <words>, the file gone
export function stopped(w: PassWorld, words: string): LoopEnd {
  w.say(words)
  w.unstop()
  return 'stopped'
}

// The usage gate is closed: said, then 30 min, ended early by a STOP or by a change to the gate itself (the board's
// Gate box: switched off, more points), looked at every LOOK seconds. The maintainer, 2026-10-09: "why didn't it unpause
// as soon as I disabled the gate? check all runners for that bug": the bug runner waited out its 30 min with the gate off
export function gateWait(w: PassWorld) {
  w.say('paused by the usage gate; looking again in 30 min, or as soon as the gate changes')
  const was = w.gateFile()
  for (let n = Math.ceil(GATE_WAIT / LOOK); n > 0 && !w.came(w.stop) && w.gateFile() === was; n--) w.sleep(LOOK)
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
    wait: (w: PassWorld) => nap(w, LOCK_WAIT, w.stop),
  }
}

// Nothing to build: <words> said once until there is, then 5 min
export function idleWait(w: PassWorld, words: string) {
  if (!w.idle()) w.say(words)
  w.setIdle(true)
  nap(w, IDLE_WAIT, w.stop)
}

// The builds of one item in a row: stuck once it was built twice and comes a third time; a build cut off is not a try.
// Counted by what the item leaves changed when it moves (inbox.ts's itemState, tools-work.py text), not its title: an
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
