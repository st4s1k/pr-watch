// The watchdog's tries for a lane (the tries mark in state/lane-<lane>.json): one time a line, in seconds since 1970;
// those in the last 12 h count, at most 3 a lane (runner/ts/doctor.ts sends no 4th). Read by the watchdog and the
// board. Pure.

export const HOURS_12 = 43200
export const MOST = 3                               // doctor sessions (and starts) per lane in 12 h

// The times in a tries file's text
export const triesIn = (text: string) => text.split(/\s+/).filter((t) => /^\d+$/.test(t)).map(Number)

// Those in the 12 h before <now> (seconds since 1970), oldest first
export const recent = (text: string, now: number) => triesIn(text).filter((t) => t > now - HOURS_12).sort((a, b) => a - b)

// How many of them in the 12 h before <now>
export const recentTries = (text: string, now: number) => recent(text, now).length

// When a lane that had <times> (recent, oldest first) is under <most> again: enough of them are 12 h old
export const freeAt = (times: number[], most: number) => (times[times.length - most] ?? 0) + HOURS_12
