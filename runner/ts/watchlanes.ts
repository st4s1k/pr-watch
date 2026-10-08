// The lanes the watchdog watches (the maintainer, 2026-10-08, on a rule limited to unsticking runners: "too narrow of
// a rule"): the three runners, the tests job, the errors loop and the health loop, each with its tmux session and its
// own lines in queue.log, as the dev board splits them (devboard/hooks/reader/lanes.ts and testsjob.ts).
import { NOT_A_LANE } from '../../devboard/hooks/reader/hang.ts'
import { lanes as split, tagged } from '../../devboard/hooks/reader/lanes.ts'
import { parse } from '../../devboard/hooks/reader/testsjob.ts'
import { BUGS, ERRORS, HEALTH, QUEUE, TESTS, TOOLS } from './control.ts'

export type Lane = {
  key: string                                       // its files' names: .watchdog-seen-<key>, .watchdog-tries-<key>
  name: string                                      // as queue.log names it: "watchdog: the bug runner …"
  tmux: string
  runner: boolean                                   // a runner (it stops with a word of its own), else a loop
}

export const LANES: Lane[] = [
  { key: 'runner', name: 'the runner', tmux: QUEUE, runner: true },
  { key: 'bugs', name: 'the bug runner', tmux: BUGS, runner: true },
  { key: 'tools', name: 'the tools runner', tmux: TOOLS, runner: true },
  { key: 'tests', name: 'the tests job', tmux: TESTS, runner: false },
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
    runner: items.filter((l) => !NOT_A_LANE.test(l)),   // not the watchdog's (its doctor's too) nor the groom's
    bugs,
    tools: tagged(log, '[tools] '),
    tests: log.filter((_, i) => job.has(i)),
    errors: tagged(log, 'errors: '),
    health: [],
  }
}
