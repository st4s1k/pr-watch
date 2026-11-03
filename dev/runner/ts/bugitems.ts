// The tests job's bug items (run-queue.sh's queue_bugs and queue_flakes). A test that failed on a release and fails
// in the rerun too becomes an S · bug item, "<test> fails on vX.Y.Z."; two or more in one test file become one item for the
// file, "<file> fails on vX.Y.Z: <n> tests." (M past 3 tests; the maintainer, 2026-10-13: one build per failing test
// file, "yes I want fast development"); a test that failed in the run and passed in the rerun
// goes in flaky.log and becomes one too, "<test_name> passes every time." (DECISIONS "A flaky test is a bug",
// 2026-10-04: the maintainer's "gotta fix the flakiness"). A test queued already is said, not queued again, and takes
// none of a run's 8 places. Pure: the runner's world (its files, git, queue-add) comes in as a World, the real one
// in world.mjs.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { shortTest } from '../../devboard/hooks/text.ts'
import type { TestsJobStep } from './testsjob.ts'

export const MOST_BUGS = 8          // a run queues at most 8 new ones: more is a broken release, its log names the rest

export type Failed = { test: string; error: string }
export type Item = { name: string; title: string; text: string }   // name: the item file's, queue-add's <name>

// What the two need of the runner's world
export type World = {
  now(): Date
  queue(): string                   // the queue's text now: WORK.md as built and on main, the inbox's items
  add(item: Item): { ok: boolean; said: string }   // queue-add: the item in the inbox; ok, and its first line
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
export const namesATest = (test: string) => /\.test_[A-Za-z0-9_]+$|^\w+(::\w+)+$/.test(test)   // or a Rust one, binary::name

// A page test draws the dashboard or panel in a browser; no bug for one (the maintainer, 2026-10-23: "park page tests")
const PAGE_FILES = ['test_pages', 'test_components', 'test_carets', 'test_mytickets', 'test_jiracomments', 'test_native.Page']
export const isPageTest = (test: string) => PAGE_FILES.some((p) => test.startsWith(p))

// <needle> in the queue's text, a title wrapped onto its next line too
export const inQueue = (queue: string, needle: string) => queue.replace(/\s+/g, ' ').includes(needle)

// The file a test_architecture.Ratchet failure names ("bin/x.py grew: ..."): its own bug, never a raised limit; else ''
export function ratchetFile(f: Failed): string {
  const m = f.test.startsWith('test_architecture.Ratchet.') ? /^(?:\w+: )?(\S+) (?:grew|has \d+ lines)/.exec(f.error) : null
  return m?.[1] ?? ''
}

// The bug item of <test>, found on release <tag> at <at> ("2026-10-07 14:41"): a check of tests/run.sh, or a test
export function bugItem(f: Failed, tag: string, at: string): Item {
  const big = ratchetFile(f)
  if (big) {
    const title = `${big} grew past its limit in ${tag}.`
    const text = `**${title}** *(S · bug)* Found by the tests job on release ${tag} (${at}): ${f.error}. Move or split ` +
      'the code into its plugin; never raise tests/architecture.json. Alone: `tests/run.sh ' + f.test + '`.\n'
    return { name: 'bug-ratchet-' + big.replace(/[^A-Za-z0-9]+/g, '-'), title, text }
  }
  const title = `${f.test} fails on ${tag}.`
  const found = `Found by the tests job on release ${tag} (${at})`
  const why = f.test.startsWith('check.')
    ? `${found}: the check "${f.test.slice('check.'.length)}" of tests/run.sh failed, no test: ${f.error}. Every ` +
      'tests/run.sh run makes its checks first (`tests/run.sh test_decisions`). Fix what it names (the item that ' +
      'brought it: its release notes); the check stays as it is.'
    : `${found}, and it fails in the rerun too. First error: ${f.error}. Alone: \`tests/run.sh ${f.test}\`. Find why: the ` +
      'item that brought it (its release notes), a test written but never run, or a real break; fix the code or the ' +
      'test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.'
  return { name: 'bug-' + f.test.replaceAll('.', '-'), title, text: `**${title}** *(S · bug)* ${why}\n` }
}

// The test file of <test>: module.Class.test_name's module (a.b.C.test_x: a.b); a check (check.x) is its own
export function fileOf(test: string): string {
  if (test.startsWith('check.')) return test
  const parts = test.split('.')
  return parts.length >= 3 ? parts.slice(0, -2).join('.') : parts[0]!
}

// The bug item of the failures <fs> in one test file, two or more, found on release <tag> at <at>
export function fileItem(file: string, fs: Failed[], tag: string, at: string): Item {
  const title = `${file} fails on ${tag}: ${fs.length} tests.`
  const tests = fs.map((f) => `\`tests/run.sh ${f.test}\` (${f.error})`).join('; ')
  const text = `**${title}** *(${fs.length > 3 ? 'M' : 'S'} · bug)* Found by the tests job on release ` +
    `${tag} (${at}), and each fails in the rerun too. One build for the file (the maintainer, 2026-10-13: "yes I want fast ` +
    'development"): run each test alone, find why (the item that brought it: its release notes, a test written but ' +
    'never run, or a real break), and fix the code or the test so it passes for the right reason; its assertions ' +
    `stay unless the feature changed them on purpose. The tests: ${tests}.\n`
  return { name: 'bug-' + file.replaceAll('.', '-'), title, text }
}

// The days flaky.log names <test> on ("2026-10-07 14:41 abc1234 a.B.test_x" a line), each once, oldest first
export function flakyDays(flakyLog: string, test: string): string[] {
  const days = flakyLog.split('\n').map((l) => l.trim().split(/\s+/)).filter((w) => w.slice(3).includes(test))
  return [...new Set(days.map((w) => w[0]!))].sort((a, b) => Number(a > b) - Number(a < b))
}

// The flaky item of <test>, which failed in the run of <sha> at <at> and passed in the rerun; <before>: its flakyDays
export function flakyItem(f: Failed, sha: string, at: string, before: string[]): Item {
  const name = shortTest(f.test)                    // module.Class.test_name's last part
  const title = `${name} passes every time.`
  let text = `**${title}** *(S · bug)* Flaky: it failed in the run of ${sha.slice(0, 7)} on ${at} and passed ` +
    `in the rerun. First error: ${f.error}. DECISIONS "A flaky test is a bug": find why it fails under load (state shared ` +
    'with another test, a wait on time, a read the test does not wait for) and fix the test or the code; its ' +
    `assertions stay. Alone: \`${f.test.includes('::') ? 'cargo nextest run ' + name : 'tests/run.sh ' + f.test}\`.`
  if (before.length) text += ` Flaky before (${before.join(' ')}): rewrite it or delete it, never retry around it.`
  return { name: 'flaky-' + name, title, text: text + '\n' }
}

// queue_bugs <tag> <log>: each test in <failed> (failedLines of <log>, the rerun's) still fails in the rerun; the new ones
// become bug items, one per test file (fileOf: a file with one new failure keeps that test's own item), at most
// MOST_BUGS new items (a test queued already takes no place: the list comes in the same order each run, so the first
// 8 would hide the rest until fixed); it stops at MOST_BUGS refused too (a broken queue-add); tests-job.json names
// each failed, and queued once queue-add took its item. Returns how many failures were new (not queued already, no
// page test): only those hold a release cut (DECISIONS, 2026-10-23)
export function queueBugs(w: World, tag: string, log: string, failedAll: string[]): number {
  const pages = failedAll.filter((l) => isPageTest(failedOf(l).test))   // no bug for a page test
  const failed = failedAll.filter((l) => !pages.includes(l))
  if (pages.length) w.say(`  tests ${tag}: page tests not queued: ${pages.map((l) => failedOf(l).test).join(', ')}`)
  let added = 0, refused = 0        // new items queue-add took, and those it refused: each counts to 8 on its own
  const isQueued = (test: string) =>  // on this release or one before: its own item, or a file's item that lists it
    inQueue(w.queue(), `**${test} fails on`) || inQueue(w.queue(), `\`tests/run.sh ${test}\``)
  const fs = failed.map(failedOf)
  const groupOf = (f: Failed) => ratchetFile(f) ? f.test : fileOf(f.test)   // a ratchet failure is its own group
  const fresh = new Map<string, Failed[]>()         // the new failures by test file, in the order they came
  for (const f of fs) if (!isQueued(f.test)) fresh.set(groupOf(f), [...(fresh.get(groupOf(f)) ?? []), f])
  const done = new Map<string, boolean>()           // a file's item tried: true when queue-add took it
  for (const f of fs) {
    const file = groupOf(f)
    if (done.has(file) && fresh.get(file)?.includes(f)) {
      w.testsJob('failed', tag, f.test)
      if (done.get(file)) w.testsJob('queued', tag, f.test)
      continue
    }
    const queued = isQueued(f.test)
    if (!queued && (added >= MOST_BUGS || refused >= MOST_BUGS)) {
      const why = added >= MOST_BUGS ? `more than ${MOST_BUGS} new failures` : `${MOST_BUGS} refused by queue-add`
      w.say(`  tests ${tag}: ${why}: the rest are in ${log}`)
      break
    }
    w.testsJob('failed', tag, f.test)
    if (queued) {
      w.say(`  tests ${tag}: ${f.test} already queued`)
      continue
    }
    const group = fresh.get(file)!
    const at = ymdhm(w.now())
    const took = w.add(group.length > 1 ? fileItem(file, group, tag, at) : bugItem(f, tag, at))
    w.say(`  tests ${tag}: ${group.length > 1 ? `${file} (${group.length} tests)` : f.test}: ${took.said}`)
    done.set(file, took.ok)
    if (!took.ok) {
      refused++
      continue
    }
    added++
    w.testsJob('queued', tag, f.test)
  }
  return [...fresh.values()].reduce((n, group) => n + group.length, 0)
}

// queue_flakes <sha> <log>: each test in <failed> (failedLines of the run's <log>) passed in the rerun:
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
