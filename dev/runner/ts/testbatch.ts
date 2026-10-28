// The tests runner looks at its queue before any session (the maintainer, 2026-10-24: "I wonder why do we get tests one
// by one, why can't we do multiple before release"): an item whose tests pass on main is done with no session; the
// first item and the S items after it go to one session, up to 5 items or every item of the first one's test file.
// Pure: the runner's world comes in as a RecheckWorld, the real one in buildworld.mjs.
import { blocks, itemOf, NUMBERED, sameTitle } from '../../devboard/hooks/reader/items.ts'
import { section } from '../../devboard/hooks/reader/queue.ts'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { failedOf, fileOf, isPageTest } from './bugitems.ts'
import { short } from './names.ts'
import { BOLD } from './queuefile.ts'

// The tests runner's notes in the build and plan prompts (moved out of buildloop.ts)
export const TESTS_RUNNER_NOTE = ' You are the TESTS runner: your build folder is ../pr-watch-work/testfix wherever the ' +
  'steps say ../pr-watch-work/dev (never touch ../pr-watch-work/dev or /bugs: other runners build there), and your item is ' +
  'the first of the tests queue (dev/queue/tests/), not the app queue: the runner moves it to dev/queue/done/tests/ when ' +
  'it ships, so use no `--changelog` in `run-queue.sh ship-docs`, and write no ' +
  'CHANGELOG section: a test fix goes out with the next bugs or features release. A test of the app is yours to ' +
  'fix; dev/ is otherwise not.'

// What the tests runner does instead of WORK.md's Tests section: its item is one failing test (or one test file), so it runs that file
// and never more (the maintainer, 2026-10-21: "it runs only the failing test's file to confirm a fix, never the full
// suite"; the full suite is the tests job's)
export const TESTS_NOTE = '\n\nRUN ONE FILE, overrides steps 3 and 5 on running tests (the maintainer, 2026-10-21, on the tests ' +
  'runner: "it runs only the failing test\'s file to confirm a fix, never the full suite"): find why the test fails ' +
  '(`TEST_JOBS=4 nice -n 10 tests/run.sh <module>.<Class>.<test>` alone), fix the code or the test so it passes for the ' +
  'right reason, then run that test\'s module once: `TEST_JOBS=4 nice -n 10 tests/run.sh <module>`. Never the whole ' +
  'suite and never a whole other module; the tests job tests the release. ' +
  'Write no page test of your own (a test that draws the dashboard or panel in a browser). A page test that is your item ' +
  'you fix like any test, alone.'

export const TESTS_PLAN_NOTE = 'You are the TESTS runner: your folder is ../pr-watch-work/testfix wherever the steps say ' +
  '../pr-watch-work/dev, and your item is the first of the tests queue (dev/queue/tests/): a failing test, ' +
  'to be run alone (`tests/run.sh <module>.<Class>.<test>`), never the full suite. ' +
  'A page test that is your item is planned and fixed like any test. '

export const MOST_BATCH = 5                         // items in one session, unless they share the first one's test file

export type BatchItem = { title: string; size: string; text: string; tests: string[]; failing?: string[] }

export type RecheckWorld = {
  recheck(sha: string, tests: string[]): string[] | null   // the tests that still fail on <sha>; null: no test ran
  dropItem(title: string, why: string): void        // the item out of the queue (inbox/tests/remove-<slug>.txt)
  say(line: string): void
}

// Each test of an item's text, "`tests/run.sh <test>`", once, in order
export const testsOf = (text: string) =>
  [...new Set([...text.matchAll(/`tests\/run\.sh ([^`\s]+)`/g)].map((m) => m[1]!))]

// A flaky item passes in a rerun: a pass proves nothing
export const flaky = (text: string) => text.includes('Flaky:')

// An item marked "Retry alone: <why>" (its batch build made no commit for it, or its fix could not leave the batch)
// (an item's text is read as one line, so the mark is found anywhere in it)
export const retried = (text: string) => /(?:^|\s)Retry alone: \S/.test(text)

// An item built alone, never in a batch: a marked one, or one with a page test (the maintainer, 2026-10-26: "Yes, the
// tests queue fixes them")
const alone = (i: BatchItem) => retried(i.text) || i.tests.some((t) => isPageTest(t))

// The items one session takes, from the top of the list: the first always; the S items after it while the first is S,
// at most 5 unless the next one has the first one's test file; never an M, L or XL one, nor one that goes alone
export function pickBatch(work: string, list: string): BatchItem[] {
  const all: BatchItem[] = []
  for (const text of blocks(section('\n' + work, `${list} (in order)`), NUMBERED)) {
    const found = itemOf(text)
    const title = new RegExp(String.raw`^\d+\. ` + BOLD).exec(text)?.[1] ?? ''   // as written: its commit's subject
    if (found) all.push({ title, size: found.size, text, tests: testsOf(text) })
  }
  const [first, ...rest] = all
  if (!first) return []
  const batch = [first]
  if (alone(first)) return batch
  const file = first.tests[0] ? fileOf(first.tests[0]) : ''
  for (const next of rest) {
    if (first.size !== 'S' || next.size !== 'S' || alone(next)) break
    if (batch.length >= MOST_BATCH && !(file && next.tests[0] && fileOf(next.tests[0]) === file)) break
    batch.push(next)
  }
  return batch
}

// The text of the queue item a commit subject names (its trailing period and markup do not count); '' when none
export const textOf = (queue: string, subject: string) =>
  blocks(queue, NUMBERED).find((t) => sameTitle(itemOf(t)?.title ?? '', subject)) ?? ''

// Which of <tests> a run's log says still fail (<lines>, the exit <status>); null when no test ran (no "Ran N tests"
// line). A run that failed and named none of them: all of them
export function failingOf(tests: string[], lines: string[], status: number | null): string[] | null {
  if (!lines.some((l) => /^Ran \d+ tests?/.test(l))) return null
  if (status === 0) return []
  const failed = failedLines(lines).map((l) => failedOf(l).test)
  const named = tests.filter((t) => failed.some((f) => f === t || f.startsWith(t + '.')))
  return named.length ? named : tests
}

// The modules a run could not import ("No module named 'tickets.test_api'")
export const unimported = (lines: string[]) =>
  [...new Set(lines.flatMap((l) => [...l.matchAll(/No module named '([^']+)'/g)].map((m) => m[1]!)))]

// A test named the old way, <plugin>.<module>..., under the name that imports, <plugin>.tests.<module>...; null: no such name
export function inTestsFolder(test: string, missing: string[]): string | null {
  const gone = missing.find((m) => m.includes('.') && (test === m || test.startsWith(m + '.')))
  return gone ? test.replace('.', '.tests.') : null
}

// The batch rechecked on <sha>: an item whose tests all pass is dropped (queue.log says it); one that still fails is kept
// with those tests in `failing`; a flaky one, one with no tests, or a run that ran no test, is kept as it is. The items left
// <stopped>: looked at between two items; on STOP the items not yet run are kept as they are
export function recheck(w: RecheckWorld, batch: BatchItem[], sha: string, stopped = () => false): BatchItem[] {
  const left: BatchItem[] = []
  const runs = batch.filter((i) => i.tests.length && !flaky(i.text)).length
  if (runs > 3) w.say(`rechecking ${runs} queued tests on main ${short(sha)}; a STOP ends it after the test running now`)
  for (const [n, item] of batch.entries()) {
    if (n > 0 && stopped()) {
      w.say('STOP file: the recheck ends')
      left.push(...batch.slice(n))
      break
    }
    if (!item.tests.length || flaky(item.text)) {
      left.push(item)
      continue
    }
    const failing = w.recheck(sha, item.tests) ?? item.tests
    if (failing.length) {
      left.push({ ...item, failing })
      continue
    }
    const said = `passes on main ${short(sha)}: done, no session`
    w.dropItem(item.title, said)
    w.say(`  ${said} (${item.title})`)
  }
  return left
}

// The build prompt's part for the items left: the order and the commits for 2 or more; for one, the tests that still fail
export function batchNote(items: BatchItem[], sha: string): string {
  const still = (i: BatchItem) => (i.failing ? ` (still failing on main ${short(sha)}: ${i.failing.join(', ')})` : '')
  if (items.length < 2) {
    const failing = items[0]?.failing
    return failing ? `\n\nOn main ${short(sha)} only these still fail: ${failing.join(', ')}.` : ''
  }
  return '\n\nYour items, in this order: ' + items.map((i, n) => `${n + 1}. ${i.title}${still(i)}`).join(' ') +
    '. Fix each in its own commit, in this order. Each commit\'s subject is its item\'s title exactly. ' +
    'This overrides steps 1 and 5\'s "one item" and "ONE commit": one ' +
    'commit per item, titles written exactly as the queue has them. An item you cannot fix gets no commit. READY names ' +
    'the top commit.'
}

// The plan session's part for 2 or more items
export const planBatchNote = (items: BatchItem[]) => items.length < 2 ? '' :
  `\n\nPlan these ${items.length} items as one; name each item's cause with file:line. Items, in order: ` +
  items.map((i) => i.title).join(' · ')
