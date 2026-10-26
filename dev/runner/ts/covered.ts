// The coverage check before a push, after the changed files' tests (docs.ts): a feature commit (lane app, the feature
// runner) ships fully covered by its own tests (the maintainer, 2026-10-26: "no feature build goes untested (fully)").
// A commit that changes code in bin/ or dashboard/ must (1) change or add a test file, (2) have each changed Python line
// run by its changed tests (measured with Python's own trace module, coverworld.mjs), (3) have each changed
// dashboard/ui/ component named by a changed test (no JS coverage tool exists here). Bug and tools builds are not
// checked. A commit that fails starts a fix session like a failing test does (ship.ts). Pure: the runner's world comes
// in as a CoverWorld, the real one in shipworld.mjs.
import { short } from './names.ts'

const PY_CODE = /^(bin|dashboard)\/.*\.py$/
const UI_CODE = /^dashboard\/ui\/.*\.js$/
const TEST_FILE = /(^|\/)tests\/test_[^/]*\.py$/    // tests/test_x.py and a feature's bin/<f>/tests/test_x.py

export type CoverWorld = {
  lane?: string                                     // '' the feature runner: the only one checked
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  fileAt(sha: string, path: string): string | null  // a file's text at <sha>; null: the commit removed it
  fixTree(sha: string): boolean                     // the fix folder, clean, at <sha>; false: it could not
  untested?(files: string[], tests: string[], log: string): string[] | null   // of these Python files, the changed
                                                    // lines no test of <tests> ran ("path:12-15"); null: not measured
  coverLog?(sha: string): string                    // sessions/cover-<sha>.log
  say(line: string): void                           // a queue.log line
}

// The module a test file runs as in tests/run.sh: tests/test_x.py is test_x, bin/f/tests/test_x.py is f.tests.test_x
export const moduleOf = (path: string) => path.replace(/^bin\//, '').replace(/\.py$/, '').replace(/^tests\//, '')
  .replaceAll('/', '.')

// <text> names the file <name> (not as the end of a longer name: chat.js is not sidechat.js)
const names = (text: string, name: string) => new RegExp(`(^|[^\\w])${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`).test(text)

// What <sha> leaves uncovered (one line each) and the log of the measuring; none when it is covered or nothing applies;
// null when the fix folder could not be put at <sha>
export function coveredCheck(w: CoverWorld, sha: string): { missing: string[]; log: string } | null {
  const none = { missing: [], log: '' }
  if (w.lane || !w.untested) return none
  const files = w.changed(sha)
  const kept = files.filter((f) => w.fileAt(sha, f) !== null)   // a file the commit removed has nothing to cover
  const python = kept.filter((f) => PY_CODE.test(f) && !TEST_FILE.test(f))
  const parts = kept.filter((f) => UI_CODE.test(f))
  if (!python.length && !parts.length) return none
  const tests = kept.filter((f) => TEST_FILE.test(f))
  if (!tests.length) {
    w.say(`  ${short(sha)} changes code and no test file`)
    return { missing: ['no test file changed or added'], log: '' }
  }
  const said = tests.map((f) => w.fileAt(sha, f)).join('\n')
  const missing = parts.filter((f) => !names(said, f.split('/').pop() ?? f))
    .map((f) => `${f} (no changed test names it)`)
  const log = w.coverLog ? w.coverLog(sha) : `sessions/cover-${short(sha)}.log`
  if (python.length) {
    if (!w.fixTree(sha)) {
      w.say(`  the fix folder could not be put at ${short(sha)} for the coverage check: stopping`)
      return null
    }
    const lines = w.untested(python, tests.map(moduleOf), log)
    if (lines === null) {
      w.say(`  the coverage of ${short(sha)} could not be measured: not held against it`)
      return none
    }
    missing.unshift(...lines)
  }
  if (!missing.length) {
    w.say(`  ${short(sha)} is covered by its own tests`)
    return none
  }
  w.say(`  ${short(sha)} is not covered by its own tests: ${missing.join(' ')}`)
  return { missing, log }
}
