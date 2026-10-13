// The Mac's sleep, out of a stage's time (on 2026-10-08 the lid was shut 04:34–10:56: the watchdog called the tests
// job's suite stuck at "52 min (usually 15 min)", most of it asleep, and spent a doctor on it). The watchdog notes at
// each look how long the Mac has slept since it started (state/.mac-sleep: "<seconds since 1970> <seconds slept>", a
// line a look, the last 24 h); between two notes the sleep is spread evenly. The board reads the same file: it knows
// the sleep up to the watchdog's last look. Pure, no $.
import { splitLines } from './io.ts'

export const SLEEP_FILE = '.mac-sleep'              // in state/
const KEEP = 24 * 3600                              // notes of the last 24 h
const DRIFT = 60                                    // a reading up to 1 min lower is the clock's drift, not a new start

export type Note = { at: number; slept: number }    // when (seconds since 1970), the seconds slept since the Mac started

// The notes in the file's text, oldest first; a line that is no note is left out
export function notes(text: string): Note[] {
  const all: Note[] = []
  for (const l of splitLines(text)) {
    const m = /^(\d+) (\d+)$/.exec(l.trim())
    if (m) all.push({ at: +m[1]!, slept: +m[2]! })
  }
  return all
}

// The notes with a new one: those of an older start of the Mac (over 1 min more sleep than now) and those past 24 h
// go; a reading a little lower than the last note keeps the last note's sleep; a note between two with the same sleep
// goes too (nothing slept there), so a day awake is a few lines
export function noted(old: Note[], read: Note): Note[] {
  const kept = old.filter((n) => n.at < read.at && n.at > read.at - KEEP && n.slept <= read.slept + DRIFT)
  const now = { at: read.at, slept: Math.max(read.slept, kept.at(-1)?.slept ?? 0) }
  const [a, b] = kept.slice(-2)
  if (a && b && a.slept === b.slept && b.slept === now.slept) kept.pop()
  return [...kept, now]
}

// The notes as the file's text
export const noteText = (list: Note[]) => list.map((n) => `${n.at} ${n.slept}\n`).join('')

// The seconds slept since the Mac started, at time <t> (seconds since 1970): spread evenly between the two notes
// around it; the first note's before them all, the last one's after them
function sleptAt(list: Note[], t: number) {
  const after = list.findIndex((n) => n.at >= t)
  if (after < 0) return list.at(-1)?.slept ?? 0
  if (after === 0) return list[0]!.slept
  const a = list[after - 1]!
  const b = list[after]!
  return a.slept + ((b.slept - a.slept) * (t - a.at)) / (b.at - a.at)
}

// The minutes the Mac slept from <from> to <to>, never more than the time between them
export function sleptBetween(list: Note[], from: Date, to: Date) {
  const span = (to.getTime() - from.getTime()) / 1000
  const slept = sleptAt(list, to.getTime() / 1000) - sleptAt(list, from.getTime() / 1000)
  return Math.max(0, Math.min(span, slept)) / 60
}
