// The tests job's bug items (run-queue.sh's queue_bugs and queue_flakes). A test that failed on a release and fails
// alone too becomes an S · bug item, "<test> fails on vX.Y.Z."; a test that failed in the full run and passed alone
// goes in flaky.log and becomes one too, "<test_name> passes every time." (DECISIONS "A flaky test is a bug",
// 2026-10-04: the maintainer's "gotta fix the flakiness"). A test queued already is said, not queued again, and takes
// none of a run's 8 places. Pure: the runner's world (its files, git, queue-add.py) comes in as a World, the real one
// in world.mjs.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { shortTest } from '../../devboard/hooks/text.ts'
import type { TestsJobStep } from './testsjob.ts'

export const MOST_BUGS = 8          // a run queues at most 8 new ones: more is a broken release, its log names the rest

export type Failed = { test: string; error: string }
export type Item = { name: string; title: string; text: string }   // name: the item file's, queue-add.py's <name>

// What the two need of the runner's world
export type World = {
  now(): Date
  queue(): string                   // the queue's text now: WORK.md as built and on main, the inbox's items
  add(item: Item): { ok: boolean; said: string }   // queue-add.py: the item in the inbox; ok, and its first line
  say(line: string): void           // a queue.log line
  testsJob(step: TestsJobStep, tag: string, test: string): void   // tests-job.json: <test> failed, or queued
  flakyLog(): string                // flaky.log as it is
  flaky(line: string): void         // one more line in flaky.log
}

// A line of failedLines() (reader/failedtests.ts) as the runner reads it: the test, its second word with no colon;
// its error, what comes after the first ": "
export function failedOf(line: string): Failed {
  const test = (line.trim().split(/\s+/)[1] ?? '').replace(/:$/, '')
  const at = line.indexOf(': ')
  return { test, error: at < 0 ? line : line.slice(at + 2) }
}

// A test the runner can run alone, module.Class.test_name: not a class whose setUpClass broke, a hung part or a check
export const namesATest = (test: string) => /\.test_[A-Za-z0-9_]+$/.test(test)

// <needle> in the queue's text, a title wrapped onto its next line too
export const inQueue = (queue: string, needle: string) => queue.replace(/\s+/g, ' ').includes(needle)

// The bug item of <test>, found on release <tag> at <at> ("2026-10-07 14:41"): a check of tests/run.sh, or a test
export function bugItem(f: Failed, tag: string, at: string): Item {
  const title = `${f.test} fails on ${tag}.`
  const found = `Found by the tests job, the full suite on release ${tag} (${at})`
  const why = f.test.startsWith('check.')
    ? `${found}: the check "${f.test.slice('check.'.length)}" of tests/run.sh failed, no test: ${f.error}. Every ` +
      'tests/run.sh run makes its checks first (`tests/run.sh test_decisions`). Fix what it names (the item that ' +
      'brought it: its release notes); the check stays as it is.'
    : `${found}, and it fails alone too. First error: ${f.error}. Alone: \`tests/run.sh ${f.test}\`. Find why: the ` +
      'item that brought it (its release notes), a test written but never run, or a real break; fix the code or the ' +
      'test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.'
  return { name: 'bug-' + f.test.replaceAll('.', '-'), title, text: `**${title}** *(S · bug)* ${why}\n` }
}

// The days flaky.log names <test> on ("2026-10-07 14:41 abc1234 a.B.test_x" a line), each once, oldest first
export function flakyDays(flakyLog: string, test: string): string[] {
  const days = flakyLog.split('\n').map((l) => l.trim().split(/\s+/)).filter((w) => w.slice(3).includes(test))
  return [...new Set(days.map((w) => w[0]!))].sort()
}

// The flaky item of <test>, which failed in the full run of <sha> at <at> and passed alone; <before>: its flakyDays
export function flakyItem(f: Failed, sha: string, at: string, before: string[]): Item {
  const name = shortTest(f.test)                    // module.Class.test_name's last part
  const title = `${name} passes every time.`
  let text = `**${title}** *(S · bug)* Flaky: it failed in the full run of ${sha.slice(0, 7)} on ${at} and passed ` +
    `alone. First error: ${f.error}. DECISIONS "A flaky test is a bug": find why it fails under load (state shared ` +
    'with another test, a wait on time, a read the test does not wait for) and fix the test or the code; its ' +
    `assertions stay. Alone: \`tests/run.sh ${f.test}\`.`
  if (before.length) text += ` Flaky before (${before.join(' ')}): rewrite it or delete it, never retry around it.`
  return { name: 'flaky-' + name, title, text: text + '\n' }
}

// queue_bugs <tag> <log>: each test in <failed> (failedLines of <log>, the rerun's) still fails alone; each becomes a
// bug item, at most MOST_BUGS new ones (one queued already takes no place: the list comes in the same order each run,
// so the first 8 would hide the rest until fixed); it stops at MOST_BUGS refused too (a broken queue-add.py);
// tests-job.json names each failed, and queued once queue-add.py took it
export function queueBugs(w: World, tag: string, log: string, failed: string[]) {
  let added = 0, refused = 0        // new items queue-add.py took, and those it refused: each counts to 8 on its own
  for (const line of failed) {
    const f = failedOf(line)
    const queued = inQueue(w.queue(), `**${f.test} fails on`)   // on this release or one before
    if (!queued && (added >= MOST_BUGS || refused >= MOST_BUGS)) {
      const why = added >= MOST_BUGS ? `more than ${MOST_BUGS} new failures` : `${MOST_BUGS} refused by queue-add.py`
      w.say(`  tests ${tag}: ${why}: the rest are in ${log}`)
      break
    }
    w.testsJob('failed', tag, f.test)
    if (queued) {
      w.say(`  tests ${tag}: ${f.test} already queued`)
      continue
    }
    const took = w.add(bugItem(f, tag, ymdhm(w.now())))
    w.say(`  tests ${tag}: ${f.test}: ${took.said}`)
    if (!took.ok) {
      refused++
      continue
    }
    added++
    w.testsJob('queued', tag, f.test)
  }
}

// queue_flakes <sha> <log>: each test in <failed> (failedLines of the full run's <log>) passed alone in the rerun:
// a line in flaky.log, and a bug item unless one is queued already
export function queueFlakes(w: World, sha: string, failed: string[]) {
  for (const line of failed) {
    const f = failedOf(line)
    if (!namesATest(f.test)) continue
    const at = ymdhm(w.now())
    const before = flakyDays(w.flakyLog(), f.test)
    w.flaky(`${at} ${sha.slice(0, 7)} ${f.test}\n`)
    const item = flakyItem(f, sha, at, before)
    const name = shortTest(f.test)
    if (inQueue(w.queue(), `**${item.title}**`)) w.say(`  flaky ${name}: already queued`)
    else w.say(`  flaky ${name}: ${w.add(item).said}`)
  }
}
