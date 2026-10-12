// Where the reader finds what the runners write (runner/paths.py has the same for the Python parts, run-queue.sh at
// its top) and the folders of pr-watch's development beside the tools.
import type { Io } from './io.ts'

export type Files = ReturnType<typeof filesOf>

// Each file from the tools root; `log`, `work`, `testsJob` and `gate` may be others, for a check of a state
export function filesOf(io: Io, given: { log?: string; work?: string; testsJob?: string; gate?: string } = {}) {
  const state = io.tools + '/state'
  const ws = io.home + '/Workspace'
  return {
    state,
    at: (name: string) => state + '/' + name,       // a file of one part's own in state/
    log: given.log || state + '/queue.log',         // one line per step of the runners and the tests job
    work: given.work || '',                         // another WORK.md, for a check (else the runners' own)
    testsJob: given.testsJob || state + '/tests-job.json',
    gate: given.gate || state + '/gate.json',       // the usage gate's numbers (the board's gate box writes it)
    live: state + '/live.log',                      // each step of the running sessions (runner/live.py)
    health: state + '/health.json',                 // the health check (runner/health.py)
    flaky: state + '/flaky.log',                    // tests that failed in a full run and passed alone
    errors: state + '/errors.json',                 // PR Watch's error records the runner triaged
    sessions: state + '/sessions.json',             // the runners' session settings
    paused: state + '/PAUSED',                      // the board's Pause
    stopped: state + '/STOPPED',                    // the board's Stop (runner/ts/stop.ts)
    stop: state + '/STOP',                          // the feature runner stops after its item
    stopBugs: state + '/STOP-bugs',
    stopTools: state + '/STOP-tools',
    answers: io.tools + '/sessions',                // each session's answer and logs
    inbox: io.tools + '/inbox',
    bugsInbox: io.tools + '/inbox/bugs',            // the bug runner's inbox, its files applied in done/
    workMd: io.tools + '/work.md',                  // the tools' own queue
    usagePy: io.tools + '/usage/usage.py',
    ws,
    repo: ws + '/pr-watch',
    test: ws + '/pr-watch-test',                    // where the tests job runs the full suite
  }
}
