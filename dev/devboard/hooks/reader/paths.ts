// Where the reader finds what the runners write and the folders of pr-watch's development: the clone is the tools root's parent, the work folders sit
// together in pr-watch-work beside the clone (or where PR_WATCH_WORK says), as runner/ts/world.mjs's folders() has them.
import type { Io } from './io.ts'

export type Files = ReturnType<typeof filesOf>

// Each file from the tools root; `log`, `work`, `testsJob` and `gate` may be others, for a check of a state
export function filesOf(io: Io, given: { log?: string; work?: string; testsJob?: string; gate?: string } = {}) {
  const state = io.tools + '/state'
  const repo = io.tools.slice(0, io.tools.lastIndexOf('/'))   // the clone
  const ws = io.work || repo.slice(0, repo.lastIndexOf('/')) + '/pr-watch-work'   // the work folders, beside the clone
  // A work folder (world.mjs's work): dev, bugs, test ...; a name from before they were grouped (pr-watch-dev, in an
  // older state file) finds its folder too
  const workDir = (name: string) => ws + '/' + name.replace(/^pr-watch-/, '')
  return {
    state,
    at: (name: string) => state + '/' + name,       // a file of one part's own in state/
    log: given.log || state + '/queue.log',         // one line per step of the runners and the tests job
    work: given.work || '',                         // another WORK.md, for a check (else the runners' own)
    testsJob: given.testsJob || state + '/tests-job.json',
    gate: given.gate || state + '/gate.json',       // the usage gate's numbers (the board's gate box writes it)
    live: state + '/live.log',                      // each step of the running sessions (tools/live.mjs)
    health: state + '/health.json',                 // the health check (run-queue.sh health-check)
    flaky: state + '/flaky.log',                    // tests that failed in a run and passed in its rerun
    errors: state + '/errors.json',                 // PR Watch's error records the runner triaged
    sessions: state + '/sessions.json',             // the runners' session settings
    paused: state + '/PAUSED',                      // the board's Pause
    stopped: state + '/STOPPED',                    // the board's Stop (runner/ts/stop.ts)
    stop: state + '/STOP',                          // the feature runner stops after its item
    stopBugs: state + '/STOP-bugs',
    stopTestfix: state + '/STOP-testfix',          // the tests runner's
    stopTools: state + '/STOP-tools',
    answers: io.tools + '/sessions',                // each session's answer and logs
    inbox: io.tools + '/inbox',
    bugsInbox: io.tools + '/inbox/bugs',            // the bug runner's inbox, its files applied in done/
    testsInbox: io.tools + '/inbox/tests',          // the tests runner's
    queue: io.tools + '/queue',                     // the queue's item files, one folder per lane: dev/queue/<lane>/
    workMd: io.tools + '/work.md',                  // the tools' own queue
    usage: io.tools + '/usage',                     // usage.ts's own files (usage-*.json); run-queue.sh usage says the numbers
    runQueue: io.tools + '/run-queue.sh',           // the dev side's tools by command: run-queue.sh <tool> <args>
    ws,
    workDir,
    repo,
    test: workDir('test'),                    // where the tests job runs the full suite
  }
}
