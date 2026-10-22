// The lanes the watchdog watches (the maintainer, 2026-10-08, on a rule limited to unsticking runners: "too narrow of
// a rule"): the four runners, the tests job, the errors loop and the health loop, each with its tmux session and its
// own lines in queue.log, as the dev board splits them (lanes.ts and testsjob.ts). One table for the watchdog
// (runner/ts/watchdog.ts) and the board (doctors.ts).
import type { BoardData } from '../model.ts'
import { NOT_A_LANE } from './hang.ts'
import { lanes as split, tagged, TESTFIX as TESTFIX_TAG } from './lanes.ts'
import { parse } from './testsjob.ts'

export const QUEUE = 'pr-watch-queue'               // each lane's tmux session
export const BUGS = 'pr-watch-bugs'
export const TESTFIX = 'pr-watch-testfix'          // the tests runner (the tests job's own: TESTS)
export const TOOLS = 'pr-watch-tools-runner'
export const TESTS = 'pr-watch-tests'
export const ERRORS = 'pr-watch-errors'
export const HEALTH = 'pr-watch-health'
// bash running run-queue.sh <one of steps> (a pattern for pgrep -f and RegExp): a Claude session whose prompt names
// such a step is none (2026-10-09: a doctor's prompt held the watchdog back while it ran, and showed a stopped runner
// as running)
const runQueue = (steps: string) => `^[^ ]*bash [^ ]*run-queue\\.sh (${steps})( |$)`
export const HAND = runQueue('push|ship|fix|park')   // a step by hand: a runner's stop waits for it
export const QUEUE_RUNS = runQueue('loop|push|ship|fix')   // the runner's loop, or a push or ship by hand

export type Lane = {
  key: string                                       // its files' names: .watchdog-seen-<key>, .watchdog-tries-<key>
  name: string                                      // as queue.log names it: "watchdog: the bug runner …"
  tmux: string
  runner: boolean                                   // a runner (it stops with a word of its own), else a loop
  pause?: PauseLane                                 // a runner or the tests job: the name its own Pause goes by (pauseFile)
}

// The runners that pause on their own (the maintainer, 2026-10-09: "I wish I could choose which runners to leave going
// overnight"): the feature runner, the bug runner, the tests runner, the tools runner; state/PAUSED pauses them all. Each pauses before
// an item too (pause here: pauseat.ts)
export const RUNNER_PAUSES = ['queue', 'bugs', 'testfix', 'tools'] as const
// And the tests job (the maintainer, 2026-10-15: "I want to be able to pause the test job, full suite on each release,
// I assume it may load the mac"): its suite ends at its Pause; state/PAUSED only holds its next one
export const PAUSE_LANES = [...RUNNER_PAUSES, 'tests'] as const
export type PauseLane = typeof PAUSE_LANES[number]
export const pauseFile = (lane: string) => `PAUSED-${lane}`   // in state/: that runner paused by you, since when
// That runner paused by you: every runner by the RUNNERS card's Pause (state/PAUSED), or this one by its own
export const heldByYou = (d: Pick<BoardData, 'pause' | 'lane_pauses'>, lane: PauseLane) => d.pause?.by === 'you' || !!d.lane_pauses?.[lane]
// A lane the watchdog leaves to you: a runner paused by either Pause, the tests job by its own only (under the top
// line's its suite still runs to its end)
export const leftToYou = (l: Lane, top: boolean, own: (lane: PauseLane) => boolean) => !!l.pause && ((l.runner && top) || own(l.pause))

export const LANES: Lane[] = [
  { key: 'runner', name: 'the runner', tmux: QUEUE, runner: true, pause: 'queue' },
  { key: 'bugs', name: 'the bug runner', tmux: BUGS, runner: true, pause: 'bugs' },
  { key: 'testfix', name: 'the tests runner', tmux: TESTFIX, runner: true, pause: 'testfix' },
  { key: 'tools', name: 'the tools runner', tmux: TOOLS, runner: true, pause: 'tools' },
  { key: 'tests', name: 'the tests job', tmux: TESTS, runner: false, pause: 'tests' },
  { key: 'errors', name: 'the errors loop', tmux: ERRORS, runner: false },
  { key: 'health', name: 'the health loop', tmux: HEALTH, runner: false },
]

// The doctors a lane had: state/<this>, one time a line (the feature runner's kept its old name)
export const triesFile = (l: Lane) => (l.key === 'runner' ? '.watchdog-tries' : `.watchdog-tries-${l.key}`)

// Each lane's own lines (its tag taken off), by its key; the health loop writes none
export function laneLines(log: string[]): Record<string, string[]> {
  const { job } = parse(log)
  const { items, bugs } = split(log, job)
  return {
    runner: items.filter((l) => !NOT_A_LANE.test(l)),   // not the watchdog's (its doctor's too), the groom's or the sweep's
    bugs,
    testfix: tagged(log, TESTFIX_TAG),
    tools: tagged(log, '[tools] '),
    tests: log.filter((_, i) => job.has(i)),
    errors: tagged(log, 'errors: '),
    health: [],
  }
}
