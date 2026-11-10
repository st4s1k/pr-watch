// The coverage check before a push, after the changed files' tests (docs.ts): a feature commit (lane app, the feature
// runner) ships fully covered by its own tests (the maintainer, 2026-10-26: "no feature build goes untested (fully)").
// A commit that changes a dashboard/ui/ component must (1) change or add a Rust test file (crates/*/tests/ or
// dev/board-window/tests/), (3) have each changed component named by a changed test (no JS coverage tool exists here).
// The old rule (2), each changed Python line run by the changed tests, is gone with the Python app (2026-11-07: no .py
// file is left outside dev/, so nothing could reach it). A bug commit is refused a page test (tools: toolsland.ts); the other lanes are not checked. A commit that fails
// starts a fix session like a failing test does (ship.ts). Pure: the runner's world comes in as a CoverWorld, the real
// one in shipworld.mjs.
import { short } from './names.ts'

const UI_CODE = /^dashboard\/ui\/.*\.js$/
const TEST_FILE = /^(crates\/[^/]+|dev\/board-window)\/tests\/.*\.rs$/   // crates/prw/tests/testsuite/x.rs, tests/x.rs

export type CoverWorld = {
  lane?: string                                     // '' the feature runner: the only one checked
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  fileAt(sha: string, path: string): string | null  // a file's text at <sha>; null: the commit removed it
  say(line: string): void                           // a queue.log line
}

// <text> names the file <name> (not as the end of a longer name: chat.js is not sidechat.js)
const names = (text: string, name: string) => new RegExp(`(^|[^\\w])${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`).test(text)

// The test files among <files> that draw a page: their text has browser:: (browser_group.rs only names the marker)
export const pageTests = (files: string[], text: (f: string) => string | null): string[] =>
  files.filter((f) => TEST_FILE.test(f) && !f.endsWith('/browser_group.rs') && (text(f) ?? '').includes('browser::'))

// What <sha> leaves uncovered (one line each); none when it is covered or nothing applies. <log> stays '' (nothing is
// measured, so there is no log): ship.ts keeps one shape for every check.
export function coveredCheck(w: CoverWorld, sha: string): { missing: string[]; log: string } {
  const none = { missing: [], log: '' }
  const kept = w.changed(sha).filter((f) => w.fileAt(sha, f) !== null)   // a file the commit removed has nothing to cover
  if (w.lane === 'bugs') {
    const pages = pageTests(kept, (f) => w.fileAt(sha, f))
    if (!pages.length) return none
    w.say(`  ${short(sha)} has a page test: ${pages.join(' ')}`)
    return { missing: pages.map((f) => `${f} (a page test in a bug or tools commit)`), log: '' }
  }
  if (w.lane) return none
  const parts = kept.filter((f) => UI_CODE.test(f))
  if (!parts.length) return none
  const tests = kept.filter((f) => TEST_FILE.test(f))
  if (!tests.length) {
    w.say(`  ${short(sha)} changes code and no test file`)
    return { missing: ['no test file changed or added'], log: '' }
  }
  const said = tests.map((f) => w.fileAt(sha, f)).join('\n')
  const missing = parts.filter((f) => !names(said, f.split('/').pop() ?? f))
    .map((f) => `${f} (no changed test names it)`)
  if (!missing.length) {
    w.say(`  ${short(sha)} is covered by its own tests`)
    return none
  }
  w.say(`  ${short(sha)} is not covered by its own tests: ${missing.join(' ')}`)
  return { missing, log: '' }
}
