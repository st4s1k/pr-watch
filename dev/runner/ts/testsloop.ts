// The tests job (run-queue.sh tests, tmux pr-watch-tests; the maintainer, 2026-10-06: "tests can be a separate parallel
// job on the release tag or something, and you can add bugfixes to the queue later"): the full suite on each new
// release tag, beside the builds, one at a time (a newer tag waits; the tags in between are covered by it); what still
// fails alone becomes an S · bug item (bugitems.ts). A release that cannot be checked out stays untested: the next
// look tries again. Its state in tests-job.json, for the board. Pure: the runner's world comes in as a TestsJobWorld,
// the real one in testsworld.mjs.
import { queueBugs } from './bugitems.ts'
import { checkout, type CheckoutWorld } from './checkout.ts'
import { suite, type SuiteWorld } from './suite.ts'
import { NAP, type LoopWorld } from './waits.ts'

export type TestsJobWorld = SuiteWorld & CheckoutWorld & LoopWorld & {
  newestTag(): string                               // the newest release tag, vX.Y.Z, fetched first; '' when none
  commitOf(tag: string): string
  testedTag(): string                               // state/.tested-tag: the last tag tested
  tested(tag: string): void
}

// One look: 'stopped' after Stop (the job ends), 'again' after a run the Mac slept through (the same tag at once),
// else 'nap'. <told>: the tags it said "no checkout" of already, once each
export function testsLook(w: TestsJobWorld, told = new Set<string>()): 'stopped' | 'again' | 'nap' {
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
  const sha = w.commitOf(tag)
  const git = checkout(w, sha, tag)
  if (git) {                                        // .tested-tag stays: the next look tries again
    if (!told.has(tag)) w.say(`tests ${tag}: no checkout, trying again: ${git}`)   // once a tag; the board's
    told.add(tag)                                   // reader ends a run at it
    w.testsJob('idle', '', '')
    return 'nap'
  }
  told.delete(tag)                                  // checked out: a later failure is said again
  w.say(`tests ${tag}: the full suite, beside the builds`)
  w.testsJob('running', tag, '')
  const ran = suite(w, sha)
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
  const told = new Set<string>()
  for (;;) {
    const next = testsLook(w, told)
    if (next === 'stopped') return
    if (next === 'nap') w.nap(NAP)
  }
}
