// The tests runner's load guard (the maintainer, 2026-10-21: "before it starts an item it waits while the load average
// is over 20"; the number is a setting, state/sessions.json's testfix load, default 20): before each item it waits
// while this Mac's load is over the limit, a minute at a time, and says "waiting: load 31" in queue.log once (the dev
// board's Tests card shows that last line). A STOP, the runner's own or Stop now, ends the wait. Pure: the runner's world
// comes in as a LoadWorld, the real one in buildworld.mjs.
import { stopsNow, type WaitsWorld } from './waits.ts'

export const LOAD_LOOK = 60                         // seconds between two looks at the load

export type LoadWorld = Pick<WaitsWorld, 'stopped' | 'came' | 'sleep' | 'say'> & {
  stop: string                                      // the runner's STOP file
  load(): number                                    // the load average of the last minute
  loadLimit(): number                               // the most it may be for an item to start
}

export function loadWait(w: LoadWorld) {
  let said = false
  for (let load = w.load(); load > w.loadLimit(); load = w.load()) {
    if (w.came(w.stop) || stopsNow(w.stopped())) return
    if (!said) w.say(`waiting: load ${Math.round(load)}`)
    said = true
    w.sleep(LOAD_LOOK)
  }
}
