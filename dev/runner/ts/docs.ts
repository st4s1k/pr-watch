// The docs check before a push, after the parse check (syntax.ts): when the item changed README.md or docs/, PR Watch's
// own test_docs runs on its commit in the fix folder (tests/run.sh test_docs: the README short, every link landing;
// it reads files only, seconds). Found 2026-10-09 by the bug runner: three builds each added a line to README.md, and
// test_docs failed only on the tests job, after the release. An item that changes no doc runs nothing. No time limit,
// as the tests job's suite: a run that hangs is the watchdog's. Pure: the runner's world comes in as a DocsWorld, the
// real one in shipworld.mjs.
import { isPageTest } from './bugitems.ts'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { short } from './names.ts'

// Browser tests the page-test list does not name; left out of the before-push run like the page tests
const BROWSER = ['test_switchhelp', 'test_native']
const leftOut = (t: string) => isPageTest(t) || BROWSER.some((p) => t.startsWith(p))

// More changed-file tests than this (a change in bin/core maps to 231 modules) are left to the tests job, which runs the
// full suite on every release; the push does not wait for them while the ship lock is held
export const MAX_TESTS = 12

// The failure lines of a test log: each failed test and check (failedLines) and each entry a message lists, like
// `crates/features/tickets/src/claims.rs:151: API-5121`
export const failureLines = (lines: string[]) =>
  [...new Set([...failedLines(lines), ...lines.filter((l) => /^[\p{L}\p{N}_./-]+:\d+: \S/u.test(l))])]

export const DOCS = /^(README\.md$|docs\/)/         // the files that start it

export type DocsWorld = {
  lane?: string                                     // 'testfix' runs its own item's tests in shipEach
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  changedTests?(sha: string, files: string[]): string[] | null   // tests/changed.py per file in the fix folder
  fixTree(sha: string): boolean                     // the fix folder, clean, at <sha>; false: it could not
  testDocs(log: string): boolean                    // tests/run.sh test_docs in the fix folder, into <log>; true: passed
  failOnMain?(tests: string[], log: string): string[]   // of these failing tests, the ones that fail on origin/main too
  itemTests?(tests: string[], log: string): string[] | null   // tests/run.sh in the fix folder; the ones failing
  failLines?(log: string): string[]                 // the failure lines of a test log: failed tests and the entries they list
  docsLog(sha: string): string                      // sessions/docs-<sha>.log
  testsLog?(sha: string): string                    // sessions/tests-<sha>.log
  say(line: string): void                           // a queue.log line
}

// The log of test_docs on <sha> when it fails; '' when it passes or no doc changed; null when the fix folder could not
// be put at <sha> (no test ran: the ship stops, the watchdog's doctor looks)
export function docsCheck(w: DocsWorld, sha: string): string | null {
  if (!w.changed(sha).some((path) => DOCS.test(path))) return ''
  if (!w.fixTree(sha)) {
    w.say(`  the fix folder could not be put at ${short(sha)} for test_docs: stopping`)
    return null
  }
  const log = w.docsLog(sha)
  if (w.testDocs(log)) {
    w.say(`  ${short(sha)} passes test_docs`)
    return ''
  }
  w.say(`  ${short(sha)} fails test_docs`)
  return log
}

// The changed files' non-page tests on <sha>: the failing ones and their log; none when they pass or none apply;
// null when the fix folder could not be put at <sha>
export function changedTestsCheck(w: DocsWorld, sha: string): { bad: string[]; log: string } | null {
  if (w.lane === 'testfix' || !w.changedTests || !w.itemTests) return { bad: [], log: '' }
  const files = w.changed(sha)
  if (!files.length) return { bad: [], log: '' }
  const raw = w.changedTests(sha, files)
  if (raw === null) {
    w.say(`  the fix folder could not be put at ${short(sha)} for its tests: stopping`)
    return null
  }
  const tests = raw.filter((t) => t && t !== 'ALL' && t !== 'test_docs' && !leftOut(t))
  if (!tests.length) return { bad: [], log: '' }
  if (tests.length > MAX_TESTS) {
    w.say(`  ${short(sha)} changes ${tests.length} test modules' worth of files: left to the tests job`)
    return { bad: [], log: '' }
  }
  if (!w.fixTree(sha)) {
    w.say(`  the fix folder could not be put at ${short(sha)} for its tests: stopping`)
    return null
  }
  const log = w.testsLog ? w.testsLog(sha) : `sessions/tests-${short(sha)}.log`
  w.say(`  ${short(sha)} runs its changed files' tests: ${tests.join(' ')}`)   // the watchdog times them apart from the Push
  let bad = w.itemTests(tests, log) ?? tests
  const mainLog = log.replace(/\.log$/, '-main.log')
  const onMain = bad.length && w.failOnMain ? w.failOnMain(bad, mainLog).filter(Boolean) : []
  if (onMain.length) {                              // red on main already: not this commit's to fix (the tests job queues it)
    // a failure line only the item has holds it (the maintainer, 2026-10-30: "Clean main, then hold new breaks")
    const had = new Set(w.failLines ? w.failLines(mainLog) : [])
    const added = (w.failLines ? w.failLines(log) : []).filter((l) => !had.has(l))
    if (added.length) w.say(`  ${short(sha)} fails on main too, and adds: ${added.join(' | ')}`)
    else {
      w.say(`  ${short(sha)} fails on main too, not held against it: ${onMain.join(' ')}`)
      bad = bad.filter((t) => !onMain.includes(t))
    }
  }
  if (!bad.length) {
    w.say(`  ${short(sha)} passes its changed files' tests (${tests.join(' ')})`)
    return { bad: [], log: '' }
  }
  w.say(`  ${short(sha)} fails its changed files' tests: ${bad.join(' ')}`)
  return { bad, log }
}

