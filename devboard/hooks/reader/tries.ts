// The watchdog's tries for a lane (state/.watchdog-tries, -bugs, -tools, …): one time a line, in seconds since 1970;
// those in the last 12 h count (at most 3 a lane: runner/ts/doctor.ts). Read by the watchdog and the board. Pure.

export const HOURS_12 = 43200

// The times in a tries file's text
export const triesIn = (text: string) => text.split(/\s+/).filter((t) => /^\d+$/.test(t)).map(Number)

// How many of them in the 12 h before <now> (seconds since 1970)
export const recentTries = (text: string, now: number) => triesIn(text).filter((t) => t > now - HOURS_12).length
