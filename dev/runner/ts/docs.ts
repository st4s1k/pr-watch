// The docs check before a push, after the parse check (syntax.ts): when the item changed README.md or docs/, PR Watch's
// own test_docs runs on its commit in the fix folder (tests/run.sh test_docs: the README short, every link landing;
// it reads files only, seconds). Found 2026-10-09 by the bug runner: three builds each added a line to README.md, and
// test_docs failed only on the tests job, after the release. An item that changes no doc runs nothing. No time limit,
// as the tests job's suite: a run that hangs is the watchdog's. Pure: the runner's world comes in as a DocsWorld, the
// real one in shipworld.mjs.
import { short } from './names.ts'

export const DOCS = /^(README\.md$|docs\/)/         // the files that start it

export type DocsWorld = {
  changed(sha: string): string[]                    // the files <sha> changed since its fork from main
  fixTree(sha: string): boolean                     // the fix folder, clean, at <sha>; false: it could not
  testDocs(log: string): boolean                    // tests/run.sh test_docs in the fix folder, into <log>; true: passed
  docsLog(sha: string): string                      // sessions/docs-<sha>.log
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
