// The tests job (run-queue.sh tests, tmux pr-watch-tests; the maintainer, 2026-10-06: "tests can be a separate parallel
// job on the release tag or something, and you can add bugfixes to the queue later"): each new release tag tested
// beside the builds, one at a time (a newer tag waits; the tags in between are covered by it): the tests of the files
// changed since the last one tested, and once a night the full suite (testpick.ts); what still fails in the rerun
// becomes an S · bug item (bugitems.ts). A release that cannot be checked out stays untested: the next look tries
// again. Its state in tests-job.json, for the board. Pure: the runner's world comes in as a TestsJobWorld, the real
// one in testsworld.mjs.
import { queueBugs } from './bugitems.ts'
import { checkout, type CheckoutWorld } from './checkout.ts'
import { suite, type SuiteWorld } from './suite.ts'
import { nightDue, planRun, type PickWorld } from './testpick.ts'
import { NAP, type LoopWorld } from './waits.ts'

export type TestsJobWorld = SuiteWorld & CheckoutWorld & LoopWorld & PickWorld & {
  newestTag(): string                               // the newest release tag, vX.Y.Z, fetched first; '' when none
  commitOf(tag: string): string
  testedTag(): string                               // state/.tested-tag: the last tag tested
  tested(tag: string): void
  base(): string                                    // state/.changed-since: the release a changed run counts from
  counted(tag: string): void
  nightRan(): Date | null                           // state/.night-ran: when the last night's run ended
  ranTheNight(at: Date): void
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
  const night = !!tag && nightDue(w.now(), w.nightRan())   // the night's run: on the newest release, tested or not
  if (!tag || (tag === w.testedTag() && !night)) {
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
  const plan = planRun(w, sha, w.base() || w.testedTag(), night)
  w.say(`tests ${tag}: ${plan.said}, beside the builds`)
  w.testsJob('running', tag, plan.kind)
  const ran = suite(w, sha, plan)
  if (ran.end === 'slept') return 'again'           // no bugs from that run: the same tag again
  w.tested(tag)                                     // first: a step after it that fails never runs the suite again
  if (plan.kind === 'nightly') w.ranTheNight(w.now())
  if (ran.end === 'passed') {
    w.say(`tests ${tag}: passed`)
    w.testsJob('passed', tag, '')
    w.counted(tag)
    return 'nap'
  }
  w.testsJob('failed', tag, '')
  const newest = w.newestTag()                      // a newer release came out meanwhile, maybe with the fix: its run
  if (newest !== tag) {                             // decides, its changed files counted from before this one's
    w.say(`tests ${tag}: failed; ${newest} is out already: its run queues what still fails`)
    return 'nap'
  }
  queueBugs(w, tag, ran.log, ran.failed)
  w.counted(tag)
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
