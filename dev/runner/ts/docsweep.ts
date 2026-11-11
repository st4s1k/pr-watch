// The watchdog's look at the daily docs sweep (the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep
// everything up to date, images docs etc"): once a day it starts one short session in its own tmux session
// (pr-watch-docs-sweep), `run-queue.sh docsweep run`. The sweep itself runs in Rust: board-window/src/cmds/docsweep/ (its
// session and `docsweep start`: sweep.rs, which holds the same DAY and DOCS_SWEEP: change both or neither).
// Pure: the world comes in as a DocsLookWorld, the real one in watchworld.mjs.
import type { ControlWorld } from './control.ts'

export const DAY = 24 * 3600                        // seconds between two sweeps
export const DOCS_SWEEP = 'pr-watch-docs-sweep'     // the tmux session of the docs sweep

export type DocsLookWorld = Pick<ControlWorld, 't' | 'has' | 'start' | 'say'> & {
  sweptAgo(): number | null                         // seconds since the last sweep began (state/.docswept); null: never
  held(): boolean                                   // no Claude session starts: a Pause, the health check red
}

// The watchdog's look at the docs sweep: starts it in its own tmux session when a day went by and nothing holds it
export function docsLook(w: DocsLookWorld): boolean {
  if (w.has(DOCS_SWEEP)) return false
  if (w.held() || (w.sweptAgo() ?? DAY) < DAY) return false
  w.start(DOCS_SWEEP, `${w.t}/run-queue.sh docsweep run`)
  w.say(`watchdog: started ${DOCS_SWEEP}`)
  return true
}
