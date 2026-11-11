// How long a runner waits after the account's usage limit stopped a session when its message names no reset time: 30 min.
// The wait itself is read from the limit's message in Rust (board-window/src/session/ends.rs), and comes back in a session's
// end; the loops and the doctors keep the 30 min here for a session that left none.

export const LIMIT_WAIT = 1800                      // seconds when the message names no reset time

// The wait in seconds, and what the runner says: "again at 20:51 (the limit resets 20:50)" or "again in 30 min"
export type LimitWait = { seconds: number; again: string }

export const NO_RESET: LimitWait = { seconds: LIMIT_WAIT, again: `again in ${LIMIT_WAIT / 60} min` }
