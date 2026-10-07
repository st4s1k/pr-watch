// The tests job (run-queue.sh tests, tmux pr-watch-tests; the maintainer, 2026-10-06: "tests can be a separate parallel
// job on the release tag or something, and you can add bugfixes to the queue later"): the full suite on each new
// release tag, beside the builds, one at a time (a newer tag waits; the tags in between are covered by it); what still
// fails alone becomes an S · bug item (bugitems.ts). Its state in tests-job.json, for the board. Pure: the runner's
// world comes in as a TestsJobWorld, the real one from cli.mjs (testsworld.mjs).
import { queueBugs } from './bugitems.ts'
import { suite, type SuiteWorld } from './suite.ts'

export const NAP = 120                              // seconds between two looks

export type TestsJobWorld = SuiteWorld & {
  stopped(): boolean                                // state/STOPPED: the dev board's Stop
  paused(): boolean                                 // state/PAUSED: the dev board's Pause
  newestTag(): string                               // the newest release tag, vX.Y.Z, fetched first; '' when none
  commitOf(tag: string): string
  testedTag(): string                               // state/.tested-tag: the last tag tested
  tested(tag: string): void
  nap(seconds: number): void                        // sleeps; Stop ends it early
}

// One look: 'stopped' after Stop (the job ends), 'again' after a run the Mac slept through (the same tag at once),
// else 'nap'
export function testsLook(w: TestsJobWorld): 'stopped' | 'again' | 'nap' {
  if (w.stopped()) {                                // Stop: a suite that runs finishes first
    w.testsJob('off', '', '')
    w.say('tests: stopped by you')
    return 'stopped'
  }
  const tag = w.newestTag()
  if (!tag || tag === w.testedTag()) {
    w.testsJob('idle', '', '')
    return 'nap'
  }
  if (w.paused()) {                                 // the dev board's Pause: a suite that runs finishes, a new one
    w.testsJob('paused', tag, '')                   // waits for Resume
    return 'nap'
  }
  w.say(`tests ${tag}: the full suite, beside the builds`)
  w.testsJob('running', tag, '')
  const ran = suite(w, w.commitOf(tag))
  if (ran.end === 'slept') return 'again'           // no bugs from that run: the same tag again
  w.tested(tag)                                     // first: a step after it that fails never runs the suite again
  if (ran.end === 'passed') {
    w.say(`tests ${tag}: passed`)
    w.testsJob('passed', tag, '')
  } else {
    w.testsJob('failed', tag, '')
    const newest = w.newestTag()                    // a newer release came out meanwhile, maybe with the fix: its run
    if (newest === tag) queueBugs(w, tag, ran.log, ran.failed)   // decides
    else w.say(`tests ${tag}: failed; ${newest} is out already: its run queues what still fails`)
  }
  return 'nap'
}

// The tests job, until Stop
export function testsJob(w: TestsJobWorld) {
  for (;;) {
    const next = testsLook(w)
    if (next === 'stopped') return
    if (next === 'nap') w.nap(NAP)
  }
}
