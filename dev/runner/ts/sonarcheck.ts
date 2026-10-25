// A build's SonarQube check before its commit (the maintainer, 2026-10-24: "would be nice to ship releases without sonar
// issues"; picked "Clean as you code"): the changed code files are scanned alone into a throwaway project, and an issue
// not open on pr-watch (main) is new. It says one line per new issue and a last line: "Sonar: clean", "Sonar: N new",
// "Sonar: skipped, <why>" or "Sonar: clean (no code)". Never fails: Docker, the server or the scan down is "skipped".
// Pure: the world comes in as a CheckWorld, the real one in sonarcheckworld.mjs.
import type { Issue } from './sonar.ts'

export type CheckWorld = {
  changed(): string[]                                          // the files the branch changed, deleted ones left out
  branch(): string
  dockerUp(): boolean
  serverUp(): boolean
  create(key: string): void                                    // the throwaway project
  drop(key: string): void
  scan(key: string, files: string[]): { timedOut?: boolean; failed?: string }
  issues(key: string): Issue[]                                 // open in the throwaway project
  mainIssues(): Issue[]                                        // open on pr-watch
  say(line: string): void
}

const CODE = /\.(py|js|mjs|ts|tsx|html)$/
const MOST_KEY = 200

export const projectKey = (branch: string) =>
  'pr-watch-build-' + branch.replace(/[^A-Za-z0-9_.-]+/g, '-').slice(0, MOST_KEY)

const firstLine = (e: unknown) => String((e as Error)?.message ?? e).split('\n')[0]
const same = (i: Issue) => `${i.rule} ${i.file} ${i.hash}`    // an issue moved to another line is still the same one

// The check; says its lines and returns the last
export function sonarCheck(w: CheckWorld): string {
  const done = (last: string) => (w.say(last), last)
  const code = w.changed().filter((f) => CODE.test(f))
  if (!code.length) return done('Sonar: clean (no code)')
  if (!w.dockerUp()) return done('Sonar: skipped, Docker not running')
  if (!w.serverUp()) return done('Sonar: skipped, SonarQube not running')
  const key = projectKey(w.branch())
  try {
    try { w.drop(key) } catch { /* a leftover of a killed check: none is fine */ }
    w.create(key)
    const ran = w.scan(key, code)
    if (ran.timedOut) return done('Sonar: skipped, timed out')
    if (ran.failed) return done(`Sonar: skipped, scan failed: ${ran.failed.split('\n')[0]}`)
    const seen = new Set(w.mainIssues().map(same))
    const fresh = w.issues(key).filter((i) => code.includes(i.file) && !seen.has(same(i)))
    for (const i of fresh) w.say(`${i.rule} ${i.file}:${i.line} ${i.message}`)
    return done(fresh.length ? `Sonar: ${fresh.length} new` : 'Sonar: clean')
  } catch (e) {
    return done(`Sonar: skipped, ${firstLine(e)}`)
  } finally {
    try { w.drop(key) } catch { /* the next check drops it first */ }
  }
}
