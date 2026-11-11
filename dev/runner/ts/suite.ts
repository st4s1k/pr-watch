// The tests job's suite (it was run-queue.sh's suite, with named and slept): one run of a release in
// ../pr-watch-work/test (checked out first: checkout.ts), by cargo nextest at 4 test threads: the whole workspace (the
// night's run) or the crates of its changed files (testpick.ts); the failed tests rerun by name, 4 at a time too (the
// maintainer, 2026-10-13: "yes" to rerunning 4 at a time); a run or a rerun the Mac slept through does not count, dark
// wake too (the watchdog notes it: darkwake.ts); a run a ticket session's wait for the Mac stopped does not count either
// (macwait.ts). Each step a queue.log line, as the board's reader reads them (devboard/hooks/reader/testsjob.ts): the
// full suite's "  suite <sha7>", the changed files' "  changed tests <sha7>", so the board's estimate comes from full
// suites only. Pure: the runner's world (cargo nextest, the clocks, queue.log) comes in as a SuiteWorld, the real one
// from testsworld.mjs.
import { nextestFailures, ranOf } from './cargo.ts'
import { failedOf, queueFlakes, type World } from './bugitems.ts'
import type { MacWait } from './macwait.ts'
import type { Plan } from './testpick.ts'

const MOST_SLEEP = 60                               // seconds of sleep a run may hold and still count
export const JOBS = 4                               // a run's test threads, and its rerun's

export type SuiteRun = { status: number | null; lines: string[] }

export type SuiteWorld = World & {
  suiteLog(sha: string): string                     // where its log goes: sessions/suite-<sha7>.log
  run(packages: string[] | null, names: string[], jobs: number, log: string): Promise<SuiteRun | { yielded: MacWait[] }>
                                                    // cargo nextest run (-p <packages>, null: the workspace) or just
                                                    // the tests <names> (with none: all), <jobs> threads, into <log>;
                                                    // { yielded }: a ticket session's wait for the Mac stopped it
  seconds(): number                                 // the clock, in seconds
  slept(): number                                   // seconds this Mac has slept since boot, dark wake too
}

// How a suite ended. failed: the lines nextestFailures reads in the log that stands (the rerun's, or the full run's when
// the rerun named none); log: that log
export type SuiteEnd = { end: 'passed' | 'failed' | 'slept' | 'yielded'; log: string; failed: string[]; yielded?: MacWait[] }

// A run the Mac slept through more than a minute (a lid closed mid-run: its timeouts fail tests that are fine): it does
// not count, the job runs the suite again
function sleptThrough(w: SuiteWorld, which: string, run: string, log: string): SuiteEnd {
  w.say(`  ${which}: the Mac slept during the ${run}: it does not count, run again`)
  return { end: 'slept', log, failed: [] }
}

// Each failed test and its first error line, in queue.log: a flake is named
export const named = (w: SuiteWorld, failed: string[]) => failed.forEach((line) => w.say('    ' + line))

// The crates of failed test names ("prw" of "prw::testsuite::a::b"), each once
const cratesOfFailed = (names: string[]) => [...new Set(names.map((n) => n.split('::')[0]!))]

// A failed run that named no test (a build error, a doctest): its first error line
const buildError = (lines: string[]) =>
  `FAIL cargo: ${(lines.find((l) => /^(?:error|FAILED)/.test(l.trim())) ?? lines.findLast((l) => l.trim()) ?? 'failed').trim()}`

// suite <sha>: one run of <sha>, checked out already: the whole workspace, or with a changed plan the crates it names
// (none: passed, nothing run); the failed tests rerun once, 4 at a time; each test that passes then is a flake (queueFlakes)
export async function suite(w: SuiteWorld, sha: string, plan?: Plan): Promise<SuiteEnd> {
  const short = sha.slice(0, 7)
  const log = w.suiteLog(sha)
  const label = plan?.kind === 'changed' ? 'changed tests' : 'suite'
  if (plan?.kind === 'changed' && plan.packages?.length === 0) {
    w.say(`  ${label} ${short}: no test covers the changed files`)
    return { end: 'passed', log, failed: [] }
  }
  const t0 = w.seconds()                            // the run's time goes into queue.log (DECISIONS "The suite has a
  const z0 = w.slept()                              // budget": 10 min at 4 jobs)
  const full = await w.run(plan?.kind === 'changed' ? plan.packages : null, [], JOBS, log)
  if ('yielded' in full) return { end: 'yielded', log, failed: [], yielded: full.yielded }
  const minutes = () => Math.floor((w.seconds() - t0) / 60)
  const text = full.lines.join('\n')
  if (full.status === 0) {
    w.say(`  ${label} ${short}: ALL CHECKS PASSED (Ran ${ranOf(text) ?? 0} tests) · ${minutes()} min`)
    return { end: 'passed', log, failed: [] }
  }
  const z1 = w.slept()                              // the rerun's start too
  if (z1 - z0 > MOST_SLEEP) return sleptThrough(w, `${label} ${short}`, 'run', log)
  const failed = nextestFailures(text)
  if (!failed.length) {                             // a build or doctest error, no test
    const line = buildError(full.lines)
    w.say(`  ${label} ${short}: ${line.slice('FAIL cargo: '.length)} (see ${log})`)
    return { end: 'failed', log, failed: [line] }
  }
  const names = failed.map((l) => failedOf(l).test)
  const ran = ranOf(text)
  w.say(`  ${label} ${short} (${minutes()} min): failed ${cratesOfFailed(names).join(' ')} - rerunning ${names.length}, ${JOBS} at a time` +
    (ran ? ` · Ran ${ran} tests` : ''))
  named(w, failed)
  const again = await w.run(null, names, JOBS, log + '.rerun')
  if ('yielded' in again) return { end: 'yielded', log, failed: [], yielded: again.yielded }
  if (again.status === 0) {
    w.say('  rerun passed: flakes under load')
    queueFlakes(w, sha, failed)
    return { end: 'passed', log, failed: [] }
  }
  if (w.slept() - z1 > MOST_SLEEP) return sleptThrough(w, `${label} ${short}`, 'rerun', log)
  const still = nextestFailures(again.lines.join('\n'))
  if (!still.length) {                              // it could not run the tests: name and queue what the full run
    const why = (again.lines.find((l) => /could not|error/.test(l)) ?? '').slice(0, 80)   // found, never "nothing named"
    w.say(`  the rerun ran no test (${why}): the full run's failures stand`)
    return { end: 'failed', log, failed }
  }
  w.say(`  rerun failed too (see ${log}.rerun)`)
  named(w, still)
  return { end: 'failed', log: log + '.rerun', failed: still }
}
