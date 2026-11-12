// The lanes the watchdog watches (the maintainer, 2026-10-08, on a rule limited to unsticking runners: "too narrow of
// a rule"): the five runners, the tests job, the errors loop and the health loop, each with its tmux session and its
// own lines in queue.log, as the dev board splits them (lanes.ts and testsjob.ts). The names are in lanetable.ts. One table for the watchdog
// (runner/ts/watchdog.ts) and the board (doctors.ts).
import type { BoardData } from '../model.ts'
import { NOT_A_LANE } from './hang.ts'
import { lanes as split, REFACTOR as REFACTOR_TAG, REFACTOR2 as REFACTOR2_TAG, tagged, TESTFIX as TESTFIX_TAG } from './lanes.ts'
import { idOf, laneBy, LANE_ROWS, RUNNERS, type LaneId, type RunnerState } from './lanetable.ts'
import { parse } from './testsjob.ts'

const tmux = (id: LaneId) => laneBy('id', id)!.tmux!      // each lane's tmux session (lanetable.ts)
export const QUEUE = tmux('app')
export const BUGS = tmux('bugs')
export const TESTFIX = tmux('tests')          // the tests runner (the tests job's own: TESTS)
export const TOOLS = tmux('tools')
export const REFACTOR = tmux('refactor')
export const REFACTOR2 = 'pr-watch-refactor-2'        // the Refactor lane's second builder (builders.ts); it shares the lane's Pause
export const TESTS = tmux('suite')
export const ERRORS = tmux('errors')
export const HEALTH = tmux('health')
// bash running run-queue.sh <one of steps> (a pattern for pgrep -f and RegExp): a Claude session whose prompt names
// such a step is none (2026-10-09: a doctor's prompt held the watchdog back while it ran, and showed a stopped runner
// as running)
const runQueue = (steps: string) => `^[^ ]*bash [^ ]*run-queue\\.sh (${steps})( |$)`
export const HAND = runQueue('push|ship|fix|park')   // a step by hand: a runner's stop waits for it
export const QUEUE_RUNS = runQueue('loop|push|ship|fix')   // the runner's loop, or a push or ship by hand

export type Lane = {
  key: string                                       // its marks' file: state/lane-<key>.json (lanestate.ts)
  name: string                                      // as queue.log names it: "watchdog: the bug runner …"
  tmux: string
  runner: boolean                                   // a runner (it stops with a word of its own), else a loop
  pause?: PauseLane                                 // a runner or the tests job: the name its own Pause goes by (its state name)
}

// The runners that pause on their own (the maintainer, 2026-10-09: "I wish I could choose which runners to leave going
// overnight"): the feature runner, the bug runner, the tests runner, the tools runner, the Refactor runner; state/PAUSED pauses them all. Each pauses before
// an item too (pause here: `pause_here` in board-window/src/loops/pass.rs)
export const RUNNER_PAUSES = RUNNERS.map((r) => r.state)
// And the tests job (the maintainer, 2026-10-15: "I want to be able to pause the test job, full suite on each release,
// I assume it may load the mac"): its suite ends at its Pause; state/PAUSED only holds its next one
export const PAUSE_LANES = LANE_ROWS.filter((r) => r.kind === 'runner' || r.kind === 'job').map((r) => r.state as PauseLane)
export type PauseLane = RunnerState | 'tests'
// That runner paused by you: every runner by the RUNNERS card's Pause (state/PAUSED), or this one by its own
export const heldByYou = (d: Pick<BoardData, 'pause' | 'lane_pauses'>, lane: PauseLane) => d.pause?.by === 'you' || !!d.lane_pauses?.[lane]
// A lane the watchdog leaves to you: a runner paused by either Pause, the tests job by its own only (under the top
// line's its suite still runs to its end)
export const leftToYou = (l: Lane, top: boolean, own: (lane: PauseLane) => boolean) => !!l.pause && ((l.runner && top) || own(l.pause))

export const LANES: Lane[] = [...LANE_ROWS.map((r) => ({
  key: r.session!, name: r.label, tmux: r.tmux!, runner: r.kind === 'runner',
  ...(r.kind === 'runner' || r.kind === 'job' ? { pause: r.state as PauseLane } : {}),
})), { key: 'refactor2', name: 'the second Refactor runner', tmux: REFACTOR2, runner: true, pause: 'refactor' }]

// Each lane's own lines (its tag taken off), by its key; the health loop writes none
export function laneLines(log: string[]): Record<string, string[]> {
  const { job } = parse(log)
  const { items, bugs } = split(log, job)
  return {
    runner: items.filter((l) => !NOT_A_LANE.test(l)),   // not the watchdog's (its doctor's too), the groom's or the sweep's
    bugs,
    testfix: tagged(log, TESTFIX_TAG),
    tools: tagged(log, '[tools] '),
    refactor: tagged(log, REFACTOR_TAG),
    refactor2: tagged(log, REFACTOR2_TAG),
    tests: log.filter((_, i) => job.has(i)),
    errors: tagged(log, 'errors: '),
    health: [],
  }
}
