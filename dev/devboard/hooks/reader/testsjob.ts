// The tests job (run-queue.sh tests, tmux pr-watch-tests: on each new release tag, beside the builds, the tests of its
// changed files; once a night the full suite) from its state file tests-job.json and its lines in queue.log. Pure: the
// caller reads the files and the processes. Its lines: "tests vX: the full suite, the night's run, beside the builds"
// or "tests vX: the changed files' tests (N files since vW), beside the builds", the run's own "  suite <sha7>: ..." (the
// full suite) or "  changed tests <sha7>: ..." (passed with "· N min", or "(N min): failed <classes> - rerunning N, 4
// at a time · Ran N tests", the failed tests as "    FAIL <test>: <error>", "  rerun passed: flakes under load" with "
// flaky <test>: ..." or "  rerun failed too"; "  changed tests <sha7>: no test covers the changed files"), then "tests
// vX: passed", or per failing test "  tests vX: <test>: place N of M: ..." (queued as an S · bug item) or "  tests vX:
// <test> already queued", or "tests vX: failed; vY is out already: ..." (vY's run queues them). "tests vX: no checkout,
// trying again: ..." comes with no run of its own: it ends one left open (a job killed mid-suite), since none runs
// then; so does "tests: paused by you: ..." (its own Pause ends the suite) and "tests vX: yielded: ..." (a ticket session
// waits for the Mac: the suite stopped, the release runs again after). The builds' own lines interleave with them;
// parse() names the job's, so the items' history reads apart. Only the full suite's lines give the time a full suite
// takes and its tests. The runner's watchdog and its health check read the job's lines here; the board's window and /progress
// make the job's whole block themselves, in Rust (board-window/src/reader/testsjob.rs, jobs.rs): the log patterns live twice.
import { stamp } from './clock.ts'

const START = /^tests (v\S+): the (full suite|changed files' tests)/
const PASSED = /^tests (v\S+): passed/
const FAILED = /^tests (v\S+): failed/            // a newer release queues its failures
const NO_CHECKOUT = /^tests (v\S+): no checkout/
const PAUSED = /^tests: paused by you/            // its own Pause: the suite running now ends
const YIELDED = /^tests (v\S+): yielded/          // a ticket session's wait for the Mac stopped the suite: it runs again
const OWN = /^tests( v\S+)?: /                    // the job's other lines (a stale index.lock removed, Resume, Stop)
const BUG = /^  tests (v\S+): (.*)/
const SUITE = /^  (suite|quick checks|changed tests) (\w{7})/
const NONE = /: no test covers/                   // a changed run with no test to run: passed
const FAIL = /^    (FAIL|ERROR) ([\w.:/-]+): (.*)/
const ADDED = /^[\w.]+: (bugs )?place \d|^[\w.]+: scrubbed \d/   // queue-add took it (not "not queued: ...")
const FULL = /  suite \w{7}(?:: ALL CHECKS PASSED.*· (\d+) min$| \((\d+) min\): failed)/

export type JobRun = {
  tag: string; start: Date | null; end: Date | null; state: string; minutes: number | null; tests: number | null
  suite: boolean; rerun: string | null; flaky: string[]; errors: Record<string, string>; queued: string[]; already: string[]
  open: boolean
}

// Each run of the job in the log, oldest first, and the indexes of the log's lines that are the job's
export function parse(log: string[]): { runs: JobRun[]; job: Set<number> } {
  const runs: JobRun[] = []
  const job = new Set<number>()
  let run: JobRun | null = null
  log.forEach((l, i) => {
    const text = stamp(l) ? l.slice(17) : l
    let m = START.exec(text)
    if (m) {
      run = { tag: m[1]!, start: stamp(l), end: null, state: 'running', minutes: null, tests: null, suite: false, rerun: null,
        flaky: [], errors: {}, queued: [], already: [], open: true }
      runs.push(run)
      job.add(i)
      return
    }
    if ((m = PASSED.exec(text))) {
      job.add(i)
      if (run && run.tag === m[1]) Object.assign(run, { state: 'passed', end: stamp(l), open: false })
      return
    }
    if ((m = FAILED.exec(text))) {
      job.add(i)
      if (run && run.tag === m[1]) Object.assign(run, { state: 'failed', end: run.end ?? stamp(l), open: false })
      return
    }
    if (NO_CHECKOUT.test(text) || PAUSED.test(text) || YIELDED.test(text)) {
      job.add(i)
      if (run?.open) Object.assign(run, { state: run.state === 'running' ? 'idle' : run.state, end: run.end ?? stamp(l),
        open: false })
      return
    }
    if (OWN.test(text)) {
      job.add(i)
      return
    }
    if ((m = BUG.exec(text))) {
      job.add(i)
      if (run && run.tag === m[1]) {
        Object.assign(run, { state: 'failed', end: stamp(l), open: false })
        const what = m[2]!
        if (what.endsWith(' already queued')) run.already.push(what.slice(0, -' already queued'.length))
        else if (ADDED.test(what)) run.queued.push(what.split(': ')[0]!)
      }
      return
    }
    if (!run || !run.open) return                  // its suite's lines come before its last words
    if ((m = SUITE.exec(text)) && !run.suite && run.state === 'running') {
      job.add(i)
      run.suite = true
      const took = /· (\d+) min$|\((\d+) min\)/.exec(text)
      const ran = /Ran (\d+) tests/.exec(text)
      run.minutes = took ? Number(took[1] || took[2]) : null
      run.tests = ran ? Number(ran[1]) : NONE.test(text) ? 0 : null
      if (!text.includes('ALL CHECKS PASSED') && !text.includes('rerunning') && !NONE.test(text)) {
        Object.assign(run, { state: 'failed', end: stamp(l) })
      }
      return
    }
    if (!run.suite) return
    if ((m = FAIL.exec(text))) {
      job.add(i)
      run.errors[m[2]!] = m[3]!.slice(0, 200)       // the rerun's words win over the full run's
    } else if (text.startsWith('  rerun passed')) {
      job.add(i)
      run.rerun = 'passed'
    } else if (text.startsWith('  rerun failed too')) {
      job.add(i)
      Object.assign(run, { rerun: 'failed', state: 'failed', end: stamp(l) })
    } else if (run.rerun === 'passed' && /^  flaky \S+: /.test(text)) {
      job.add(i)
      run.flaky.push(text.trim().split(/\s+/)[1]!.replace(/:+$/, ''))
    }
  })
  return { runs, job }
}

// The last full suite's minutes (passed, or failed before its rerun), from any run, the items' old ones too
export function suiteMinutes(log: string[]) {
  for (let i = log.length - 1; i >= 0; i--) {
    const m = FULL.exec(log[i]!)
    if (m) return Number(m[1] || m[2])
  }
  return null
}
