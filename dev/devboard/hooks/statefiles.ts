// The runner's state files as it writes them: one typed description, shared by the runner's parts in TypeScript
// (runner/ts/, which write them) and the board's reader (reader/, which reads them). A part of run-queue.sh that moves
// to TypeScript adds the files it writes here (specs/runner-typescript.md). Each read keeps only the fields of the
// right type, so a file cut short or edited by hand reads as less, never as wrong.
import { asRecord, str } from './reader/io.ts'

// tests-job.json: the tests job (run-queue.sh tests), what the board's Tests job card shows
export const TESTS_JOB_STATES = ['running', 'idle', 'passed', 'failed', 'paused', 'off'] as const
export type TestsJobState = (typeof TESTS_JOB_STATES)[number]

export type TestsJobFile = {
  state?: string                // one of TESTS_JOB_STATES
  at?: string                   // when it was written, this Mac's time: 2026-10-07T14:41:05
  tag?: string                  // the release tag it runs, or ran last
  since?: string                // running: when the suite began
  kind?: string                 // the run's kind: changed (the changed files' tests) or nightly (the full suite)
  failed?: string[]             // the tests that failed on <tag>
  queued?: string[]             // of those, the ones queued as bug items
  note?: string
  sonar?: string                // the SonarQube scan after the last run: "3 new queued, 412 maintainability"
  minutes?: number              // the last suite's minutes
  lastDone?: { tag: string | null; state: string; at: string; kind?: string }   // the last suite that ended: passed
                                                // or failed
}

const strings = (v: unknown) => (Array.isArray(v) ? v.filter((s): s is string => typeof s === 'string') : undefined)

// tests-job.json as read: undefined (no file), bad JSON or a field of another type reads as less
export function testsJobFile(raw: unknown): TestsJobFile {
  const r = asRecord(raw)
  const out: TestsJobFile = {}
  for (const k of ['state', 'at', 'tag', 'since', 'note', 'kind', 'sonar'] as const) if (typeof r[k] === 'string') out[k] = r[k]
  for (const k of ['failed', 'queued'] as const) {
    const list = strings(r[k])
    if (list) out[k] = list
  }
  if (typeof r.minutes === 'number') out.minutes = r.minutes
  const last = asRecord(r.lastDone)
  if (typeof last.state === 'string') {
    out.lastDone = { tag: typeof last.tag === 'string' ? last.tag : null, state: last.state, at: str(last.at) }
    if (typeof last.kind === 'string') out.lastDone.kind = last.kind
  }
  return out
}

// origin-lock.json: the lock on origin that lets one Mac's runners build (board-window/src/control/originlock.rs); no file: this Mac
// holds none and waits for none
export type OriginLockFile = {
  host: string                  // who holds it: this Mac (mine) or another; '' when it could not be read
  since: string                 // when that Mac took it, UTC: 2026-10-13T08:42:00Z
  mine: boolean                 // this Mac holds it
  renewed: number               // when it was last renewed, in seconds since 1970
  offline: boolean              // the last take or renewal did not reach origin
}

// origin-lock.json as read: null when there is none or it is not an object; a field of another type reads as empty
export function originLockFile(raw: unknown): OriginLockFile | null {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return null
  const r = asRecord(raw)
  return { host: str(r.host), since: str(r.since), mine: r.mine === true,
    renewed: typeof r.renewed === 'number' ? r.renewed : 0, offline: r.offline === true }
}
