// How often the board does what, in one place. Pure.
export const TICK_MS = 1000                 // the countdown on the open pane
export const FRAME_MS = 125                 // a spinner frame
export const LOCAL_EVERY_TICKS = 10         // the local files are read every 10 ticks while the pane is open
// GitHub is asked 30 s after a change or a press, then after twice as long for each read that finds nothing new, up to 15
// min (the program's pace.rs; so are Jira and the WORK.md URL checks); the closed pane's read comes at most once a minute, for the status line
export const CLOSED_EVERY_MS = 60000
export const PACE_EVERY_MS = 5000          // how often the Jira probe and the pause look at their clocks (jira.ts, pause.ts)
