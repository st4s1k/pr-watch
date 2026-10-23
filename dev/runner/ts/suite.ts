// The tests job's suite (it was run-queue.sh's suite, with named and slept): one run of a release in
// ../pr-watch-work/test (checked out first: checkout.ts), at 4 jobs: the full suite (the night's run) or the tests of
// its changed files (testpick.ts); the failed tests rerun by name, 4 at a time too (their module when a setUpClass broke
// or a part hung; the maintainer, 2026-10-13: "yes" to rerunning 4 at a time); a run or a rerun the Mac slept through
// does not count, dark wake too (the watchdog notes it: darkwake.ts); a run a ticket session's wait for the Mac stopped
// does not count either (macwait.ts). Each step a queue.log line, as the board's reader reads them
// (devboard/hooks/reader/testsjob.ts): the full suite's "  suite <sha7>", the changed files' "  changed tests <sha7>", so the board's estimate comes from full suites only. Pure: the runner's world (tests/run.sh, the clocks,
// queue.log) comes in as a SuiteWorld, the real one from testsworld.mjs.
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { failedOf, namesATest, queueFlakes, type World } from './bugitems.ts'
import type { MacWait } from './macwait.ts'
import type { Plan } from './testpick.ts'

const MOST_SLEEP = 60                               // seconds of sleep a run may hold and still count
export const JOBS = 4                               // a run's jobs at once, and its rerun's

export type SuiteWorld = World & {
  suiteLog(sha: string): string                     // where its log goes: sessions/suite-<sha7>.log
  run(tests: string[], jobs: number, log: string): Promise<string[] | { yielded: MacWait[] }>   // tests/run.sh <tests>
                                                    // at TEST_JOBS=<jobs> into <log>; { yielded }: a ticket session's
                                                    // wait for the Mac stopped it
  seconds(): number                                 // the clock, in seconds
  slept(): number                                   // seconds this Mac has slept since boot, dark wake too
}

// How a suite ended. failed: the lines failedLines reads in the log that stands (the rerun's, or the full run's when
// the rerun ran nothing); log: that log
export type SuiteEnd = { end: 'passed' | 'failed' | 'slept' | 'yielded'; log: string; failed: string[]; yielded?: MacWait[] }

const passed = (lines: string[]) => lines.some((l) => l.startsWith('ALL CHECKS PASSED'))
const last = (lines: string[]) => lines.at(-1) ?? ''
const ranOf = (lines: string[]) => /Ran \d+ tests?/.exec(last(lines))?.[0] ?? ''   // tests/run.sh's count, its last line

// The modules tests/run.sh names in its "== failed: <module> [n/m]" lines, each once, in order
export function failedModules(lines: string[]): string[] {
  const each = lines.filter((l) => l.startsWith('== failed: ')).map((l) => l.slice('== failed: '.length).split(' ')[0]!)
  return [...new Set(each.filter(Boolean))].sort((a, b) => Number(a > b) - Number(a < b))
}

// What the rerun takes: only the tests that failed, not their whole module (2026-10-04: test_pages alone took 25 min
// for 4 failed tests); the modules when a name is no test (a setUpClass, a check) or a module has no named test (a
// part that hung)
export function rerunOf(modules: string[], names: string[]): string[] {
  const hasOne = (m: string) => names.some((n) => n.startsWith(m + '.'))
  return names.length > 0 && names.every(namesATest) && modules.every(hasOne) ? names : modules
}

// A run the Mac slept through more than a minute (a lid closed mid-run: its timeouts fail tests that are fine): it does
// not count, the job runs the suite again
function sleptThrough(w: SuiteWorld, which: string, run: string, log: string): SuiteEnd {
  w.say(`  ${which}: the Mac slept during the ${run}: it does not count, run again`)
  return { end: 'slept', log, failed: [] }
}

// Each failed test and its first error line, in queue.log: a flake is named
export const named = (w: SuiteWorld, failed: string[]) => failed.forEach((line) => w.say('    ' + line))

// suite <sha>: one run of <sha>, checked out already: the full suite, or with a changed plan the tests it names (none:
// passed, nothing run); the failed tests rerun once, 4 at a time; each test that passes then is a flake (queueFlakes)
export async function suite(w: SuiteWorld, sha: string, plan?: Plan): Promise<SuiteEnd> {
  const short = sha.slice(0, 7)
  const log = w.suiteLog(sha)
  const label = plan?.kind === 'changed' ? 'changed tests' : 'suite'
  if (plan?.kind === 'changed' && !plan.tests.length) {
    w.say(`  ${label} ${short}: no test covers the changed files`)
    return { end: 'passed', log, failed: [] }
  }
  const t0 = w.seconds()                            // the run's time goes into queue.log (DECISIONS "The suite has a
  const z0 = w.slept()                              // budget": 10 min at 4 jobs)
  const full = await w.run(plan?.kind === 'changed' ? plan.tests : [], JOBS, log)
  if (!Array.isArray(full)) return { end: 'yielded', log, failed: [], yielded: full.yielded }
  const minutes = () => Math.floor((w.seconds() - t0) / 60)
  if (passed(full)) {
    w.say(`  ${label} ${short}: ${last(full)} · ${minutes()} min`)
    return { end: 'passed', log, failed: [] }
  }
  const z1 = w.slept()                              // the rerun's start too
  if (z1 - z0 > MOST_SLEEP) return sleptThrough(w, `${label} ${short}`, 'run', log)
  const failed = failedLines(full)
  const modules = failedModules(full)
  if (!modules.length) {                            // a check of tests/run.sh, no test
    w.say(`  ${label} ${short}: ${last(full)} (see ${log})`)
    return { end: 'failed', log, failed }
  }
  const rerun = rerunOf(modules, failed.map((l) => failedOf(l).test))
  const ran = ranOf(full)
  w.say(`  ${label} ${short} (${minutes()} min): failed ${modules.join(' ')} - rerunning ${rerun.length}, ${JOBS} at a time` +
    (ran ? ` · ${ran}` : ''))
  named(w, failed)
  const again = await w.run(rerun, JOBS, log + '.rerun')
  if (!Array.isArray(again)) return { end: 'yielded', log, failed: [], yielded: again.yielded }
  if (passed(again)) {
    w.say('  rerun passed: flakes under load')
    queueFlakes(w, sha, failed)
    return { end: 'passed', log, failed: [] }
  }
  if (w.slept() - z1 > MOST_SLEEP) return sleptThrough(w, `${label} ${short}`, 'rerun', log)
  if (!again.some((l) => /^Ran [1-9][0-9]* tests?/.test(l))) {   // it could not list the tests: name and queue what
    const why = (again.find((l) => /could not|Error/.test(l)) ?? '').slice(0, 80)   // the full run found, never
    w.say(`  the rerun ran no test (${why}): the full run's failures stand`)      // "nothing named"
    return { end: 'failed', log, failed }
  }
  w.say(`  rerun failed too (see ${log}.rerun)`)
  const still = failedLines(again)
  named(w, still)
  return { end: 'failed', log: log + '.rerun', failed: still }
}
