// The tests job's suite (it was run-queue.sh's suite, with named and slept): the full suite of one release in
// ../pr-watch-test, at 4 jobs; the failed tests rerun alone, by name (their module when a setUpClass broke or a part
// hung); a run the Mac slept through does not count. A release that changes only text runs the quick checks first.
// Each step a queue.log line, as the board's reader reads them (devboard/hooks/reader/testsjob.ts). Pure: the
// runner's world (git, tests/run.sh, the clocks, queue.log) comes in as a SuiteWorld, the real one from
// testsworld.mjs.
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { failedOf, namesATest, queueFlakes, type World } from './bugitems.ts'

const TEXT_ONLY = /^(skills\/.*\.md|docs\/.*\.md|README\.md|WORK\.md|DECISIONS\.md|CHANGELOG\.md)$/
const QUICK = ['test_decisions', 'test_install']    // the quick checks of a release that changes only text
const MOST_SLEEP = 60                               // seconds of sleep a run may hold and still count

export type SuiteWorld = World & {
  checkout(sha: string): string                     // ../pr-watch-test at <sha>: '' when done, else what git said
  changed(sha: string): string[]                    // the files <sha> changes against origin/main
  suiteLog(sha: string): string                     // where its log goes: sessions/suite-<sha7>.log
  run(tests: string[], jobs: number, log: string): string[]   // tests/run.sh <tests> at TEST_JOBS=<jobs> into <log>
  seconds(): number                                 // the clock, in seconds
  slept(): number                                   // seconds this Mac has slept since boot
}

// How a suite ended. failed: the lines failedLines reads in the log that stands (the rerun's, or the full run's when
// the rerun ran nothing); log: that log, '' when nothing ran
export type SuiteEnd = { end: 'passed' | 'failed' | 'slept'; log: string; failed: string[] }

const passed = (lines: string[]) => lines.some((l) => l.startsWith('ALL CHECKS PASSED'))
const last = (lines: string[]) => lines.at(-1) ?? ''

// The modules tests/run.sh names in its "== failed: <module> [n/m]" lines, each once, in order
export function failedModules(lines: string[]): string[] {
  const each = lines.filter((l) => l.startsWith('== failed: ')).map((l) => l.slice('== failed: '.length).split(' ')[0]!)
  return [...new Set(each.filter(Boolean))].sort()
}

// What the rerun takes: only the tests that failed, not their whole module (2026-10-04: test_pages alone took 25 min
// for 4 failed tests); the modules when a name is no test (a setUpClass, a check) or a module has no named test (a
// part that hung)
export function rerunOf(modules: string[], names: string[]): string[] {
  const hasOne = (m: string) => names.some((n) => n.startsWith(m + '.'))
  return names.length > 0 && names.every(namesATest) && modules.every(hasOne) ? names : modules
}

// Each failed test and its first error line, in queue.log: a flake is named
export const named = (w: SuiteWorld, failed: string[]) => failed.forEach((line) => w.say('    ' + line))

// suite <sha>: the full suite of <sha> (the quick checks first when it changes only text), the failed tests rerun
// alone once; each test that passes alone then is a flake (queueFlakes)
export function suite(w: SuiteWorld, sha: string): SuiteEnd {
  const short = sha.slice(0, 7)
  const log = w.suiteLog(sha)
  const git = w.checkout(sha)
  if (git) {
    w.say(`  suite ${short}: no checkout in ../pr-watch-test: ${git}`)
    return { end: 'failed', log: '', failed: [] }
  }
  const changed = w.changed(sha)
  if (changed.length && changed.every((f) => TEXT_ONLY.test(f))) {
    const quick = w.run(QUICK, 4, log)
    if (passed(quick)) {
      w.say(`  quick checks ${short} (text only): ${last(quick)}`)
      return { end: 'passed', log, failed: [] }
    }
  }
  const t0 = w.seconds()                            // the run's time goes into queue.log (DECISIONS "The suite has a
  const z0 = w.slept()                              // budget": 10 min at 4 jobs)
  const full = w.run([], 4, log)
  const minutes = () => Math.floor((w.seconds() - t0) / 60)
  if (passed(full)) {
    w.say(`  suite ${short}: ${last(full)} · ${minutes()} min`)
    return { end: 'passed', log, failed: [] }
  }
  if (w.slept() - z0 > MOST_SLEEP) {                // a lid closed mid-run: its timeouts fail tests that are fine
    w.say(`  suite ${short}: the Mac slept during the run: it does not count, run again`)
    return { end: 'slept', log, failed: [] }
  }
  const failed = failedLines(full)
  const modules = failedModules(full)
  if (!modules.length) {                            // a check of tests/run.sh, no test
    w.say(`  suite ${short}: ${last(full)} (see ${log})`)
    return { end: 'failed', log, failed }
  }
  const rerun = rerunOf(modules, failed.map((l) => failedOf(l).test))
  w.say(`  suite ${short} (${minutes()} min): failed ${modules.join(' ')} - rerunning ${rerun.length} alone`)
  named(w, failed)
  const again = w.run(rerun, 1, log + '.rerun')
  if (passed(again)) {
    w.say('  rerun passed: flakes under load')
    queueFlakes(w, sha, failed)
    return { end: 'passed', log, failed: [] }
  }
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
