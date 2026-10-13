// How often the board does what, in one place. Pure.
export const TICK_MS = 1000                 // the countdown on the open pane
export const FRAME_MS = 125                 // a spinner frame
export const LOCAL_EVERY_TICKS = 10         // the local files are read every 10 ticks while the pane is open
export const CHECK_EVERY_MS = 30000         // GitHub is asked every 30 s while the pane is open
export const CLOSED_EVERY_MS = 60000        // one read a minute while it is closed, for the status line
export const URLS_EVERY_MS = 2 * 60000      // the URLs a WORK.md check waits on, every 2 minutes like Jira (checks.ts)
