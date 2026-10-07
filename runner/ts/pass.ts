// What the two build loops do alike at each pass (buildloop.ts, toolsloop.ts): STOP ends them after their item, the
// usage gate holds new builds, an empty list is said once and looked at again, an item that does not move stops them.
// Pure: the runner's world comes in as a PassWorld (the real one: waitsworld.mjs's passWorld).
import { nap, type WaitsWorld } from './waits.ts'

export const GATE_WAIT = 1800                       // seconds before the usage gate is asked again
export const IDLE_WAIT = 300                        // before an empty list is looked at again
export const BETWEEN = 30                           // between two items
export const MOST_TRIES = 2                         // builds of one item before the runner stops

// How a loop ended: STOP (the maintainer's), its queue done, or stopping (said why; the watchdog looks)
export type LoopEnd = 'stopped' | 'done' | 'stopping'

export type PassWorld = WaitsWorld & {
  stop: string                                      // its STOP file: it ends after its item
  unstop(): void                                    // that file gone
  gate(): boolean                                   // usage/usage.py --gate: false while builds wait
  idle(): boolean                                   // its idle mark (state/.bugs-idle, .tools-idle): the empty list said
  setIdle(on: boolean): void
}

// STOP came: said with <words>, the file gone
export function stopped(w: PassWorld, words: string): LoopEnd {
  w.say(words)
  w.unstop()
  return 'stopped'
}

// The usage gate is closed: said, then 30 min (a STOP ends the wait early)
export function gateWait(w: PassWorld) {
  w.say('paused by the usage gate; looking again in 30 min')
  nap(w, GATE_WAIT, w.stop)
}

// Nothing to build: <words> said once until there is, then 5 min
export function idleWait(w: PassWorld, words: string) {
  if (!w.idle()) w.say(words)
  w.setIdle(true)
  nap(w, IDLE_WAIT, w.stop)
}

// The builds of one item in a row: stuck once it was built more than twice; a build cut off is not a try
export function tries() {
  let last = ''
  let count = 0
  return {
    stuck: (item: string) => {
      count = item === last ? count + 1 : 1
      last = item
      return count > MOST_TRIES
    },
    again: () => {
      count--
    },
  }
}
