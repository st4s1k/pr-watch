// The tests job's state file, tests-job.json, as the tests job (run-queue.sh tests) moves on: what the board's Tests
// job card shows. Pure: cli.mjs reads the file and writes it back. Its fields: devboard/hooks/statefiles.ts.
import { TESTS_JOB_STATES, type TestsJobFile } from '../../devboard/hooks/statefiles.ts'
import { iso, isoSeconds, round } from '../../devboard/hooks/reader/clock.ts'

// What tests_state is told: a state, or "queued" (a failed test queued as a bug item: the state stays failed)
export const TESTS_JOB_STEPS = [...TESTS_JOB_STATES, 'queued'] as const
export type TestsJobStep = (typeof TESTS_JOB_STEPS)[number]

export const isTestsJobStep = (s: string): s is TestsJobStep => (TESTS_JOB_STEPS as readonly string[]).includes(s)

// The file after <step> at <now>. <tag>: the release it runs ("": the one before). <detail>: with running, the kind of
// run (changed, nightly: testpick.ts); with failed, a test that failed; with queued, one queued as a bug item; else a
// note
export function testsJobNext(old: TestsJobFile, step: TestsJobStep, tag: string, detail: string, now: Date): TestsJobFile {
  const at = isoSeconds(now)
  const next: TestsJobFile = { ...old, state: step === 'queued' ? 'failed' : step, at }
  if (tag) next.tag = tag
  if (step === 'idle' && old.lastDone?.tag) next.tag = old.lastDone.tag   // idle shows the last suite that ended, not
                                                    // one cut off mid-run
  if (step === 'running') {
    Object.assign(next, { since: at, failed: [], queued: [] })
    if (detail) next.kind = detail
    else delete next.kind
  } else if (detail) {
    if (step === 'failed' || step === 'queued') next[step] = [...(old[step] || []), detail]
    else next.note = detail
  }
  const since = iso(old.since)
  if ((step === 'passed' || step === 'failed') && since) {   // a suite ended: its minutes, and it is the last one done
    next.minutes = round((now.getTime() - since.getTime()) / 60000)
    next.lastDone = { tag: next.tag ?? null, state: step, at, ...(next.kind ? { kind: next.kind } : {}) }
  }
  return next
}
