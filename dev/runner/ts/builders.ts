// How many builders a lane has (the Refactor lane builds two at once; the maintainer, 2026-11-03: "go with A"). Pure: the
// files are read in the world (control.ts). Which item each holds is Rust's (board-window/src/loops/builders.rs).
import { REFACTOR2 } from '../../devboard/hooks/reader/watchlanes.ts'
import { REFACTOR2 as REFACTOR2_TAG } from '../../devboard/hooks/reader/lanes.ts'

export { REFACTOR2 }                                   // the second Refactor builder's tmux session
export { REFACTOR2_TAG }                               // its queue.log tag, the board reader's twin

// The lane's builders: state/sessions.json says {"refactor": {"builders": 1}} to turn the second off; else refactor 2, others 1
export function buildersOf(sessionsText: string, lane: string): number {
  if (lane !== 'refactor') return 1
  try {
    const n = JSON.parse(sessionsText)?.refactor?.builders
    return n === 1 ? 1 : 2
  } catch {
    return 2
  }
}
