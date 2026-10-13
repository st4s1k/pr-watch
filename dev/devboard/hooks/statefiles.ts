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
  failed?: string[]             // the tests that failed on <tag>
  queued?: string[]             // of those, the ones queued as bug items
  note?: string
  minutes?: number              // the last suite's minutes
  lastDone?: { tag: string | null; state: string; at: string }   // the last suite that ended: passed or failed
}

const strings = (v: unknown) => (Array.isArray(v) ? v.filter((s): s is string => typeof s === 'string') : undefined)

// tests-job.json as read: undefined (no file), bad JSON or a field of another type reads as less
export function testsJobFile(raw: unknown): TestsJobFile {
  const r = asRecord(raw)
  const out: TestsJobFile = {}
  for (const k of ['state', 'at', 'tag', 'since', 'note'] as const) if (typeof r[k] === 'string') out[k] = r[k]
  for (const k of ['failed', 'queued'] as const) {
    const list = strings(r[k])
    if (list) out[k] = list
  }
  if (typeof r.minutes === 'number') out.minutes = r.minutes
  const last = asRecord(r.lastDone)
  if (typeof last.state === 'string') out.lastDone = { tag: typeof last.tag === 'string' ? last.tag : null, state: last.state, at: str(last.at) }
  return out
}
