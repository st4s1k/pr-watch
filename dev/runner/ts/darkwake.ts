// The Mac's dark wake counted as sleep (2026-10-14: the lid closed at 03:49; from 04:21 to 07:00 the Mac stayed in
// dark wake, no screen, slow, no network, and both clocks counted it as awake: the watchdog called the tests job's
// suite stuck and spent a doctor on it). At each look the watchdog notes in state/.mac-dark "<seconds since 1970>
// <seconds the clocks slept> <seconds of dark wake>", the last two since the Mac started. A look that finds no
// Graphics in `pmset -g systemstate` adds its awake time to the dark wake, at most 5 min. The sleep the watchdog notes
// (state/.mac-sleep) and the one the tests job reads are the clocks' plus this. Pure, no $.

export const DARK_FILE = '.mac-dark'                // in state/
const MOST = 300                                    // seconds one look adds at most: a longer gap (a doctor ran) was
// not all dark
const DRIFT = 60                                    // a reading up to 1 min lower is the clock's drift, not a new start

export type Dark = { at: number; slept: number; dark: number }

// The Mac in dark wake: pmset's capabilities line has no Graphics; no such line (pmset failed) is awake, as before
export function darkIn(systemstate: string) {
  const line = systemstate.split('\n').find((l) => l.includes('Capabilities are:'))
  return !!line && !/\bGraphics\b/.test(line)
}

// The note in the file's text; none when it is no note
export function darkOf(text: string): Dark | null {
  const m = /^(\d+) (\d+) (\d+)$/.exec(text.trim())
  return m ? { at: +m[1]!, slept: +m[2]!, dark: +m[3]! } : null
}

export const darkText = (d: Dark) => `${d.at} ${d.slept} ${d.dark}\n`

// The note is of this start of the Mac: its clocks slept no more than now
const thisStart = (old: Dark | null, slept: number): old is Dark => !!old && old.slept <= slept + DRIFT

// The dark wake noted, when the note is of this start of the Mac; else none
export const darkNow = (old: Dark | null, slept: number) => (thisStart(old, slept) ? old.dark : 0)

// The note after a look at <at>, the clocks' sleep then <slept>, <dark>: the look found the Mac in dark wake. The time
// since the last look that the clocks did not sleep is added when dark
export function darkNext(old: Dark | null, at: number, slept: number, dark: boolean): Dark {
  if (!thisStart(old, slept)) return { at, slept, dark: 0 }   // the first look, or a new start of the Mac
  const awake = at - old.at - Math.max(0, slept - old.slept)
  return { at, slept: Math.max(slept, old.slept), dark: old.dark + (dark ? Math.max(0, Math.min(MOST, awake)) : 0) }
}
