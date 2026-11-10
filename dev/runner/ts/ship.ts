// A built item shipped (it was run-queue.sh's ship): the parse check (syntax.ts), the cargo check of a commit under crates/
// (cargo.ts: this Mac's, the three systems run once a day on main's head, systemsday.ts), the docs check and the changed
// files' tests (docs.ts) and, for a feature, the coverage check (covered.ts), one fix session for each check that fails, then
// the push (none when its item was parked, dropped or edited meanwhile: held) and the release under the ship lock (push.ts); shipping never waits for the full suite (the tests job tests
// each release). A check that timed out twice on a file, or a fix folder
// that could not be checked out, stops the ship with no fix session: the runner stops, the watchdog's doctor looks.
// A fix session that does not finish or leaves the check failing gets one more, on Opus, high (none when it ran on
// Opus). Still failing after those, or a fix session that did not finish: the item is parked (park.ts, found by
// the title its build started with) and the queue goes on. A fix session stopped by the account's usage limit is
// tried again once the limit resets (limitwait.ts), never parked. A ticket session that waits for the Mac holds each
// check (macwait.ts). Pure: the runner's world comes in as a ShipWorld,
// the real one in shipworld.mjs.
import { cargoCheck, type CargoWorld } from './cargo.ts'
import { coveredCheck, type CoverWorld } from './covered.ts'
import { changedTestsCheck, docsCheck, type DocsWorld } from './docs.ts'
import { queued, type BugsWorld } from './bugswait.ts'
import { holdWhile } from './macwait.ts'
import { short, shown } from './names.ts'
import { park, retryAlone, type ParkWorld } from './park.ts'
import { CUT_WAIT } from './toolsland.ts'
import { pushAndRelease, type PushWorld } from './push.ts'
import type { SessionEnd, SessionOpts } from './session.ts'
import { shipEach, type EachWorld } from './shipeach.ts'
import { itemChanged, itemEnded, itemSeen, markShipped, noteShip, notePushed, settleLeft, titleFor, type MarkWorld } from './shipmark.ts'
import { syntaxCheck, type CheckWorld } from './syntax.ts'

export const NAMED = 3                              // the files a park names, at most

export type ShipWorld = PushWorld & ParkWorld & CheckWorld & DocsWorld & CargoWorld & CoverWorld & EachWorld & MarkWorld & BugsWorld & {
  session(task: string, label: string, opts?: SessionOpts): Promise<SessionEnd>   // one Claude session in ../pr-watch
  dev: string                                       // the build folder: the next item is being built in it
}

// How a ship ended: on main and released, parked (the queue goes on), retried (put back at the top, to be built alone), held (Bugs are queued: the branch is kept, the
// item is neither shipped nor parked, the loop ships it again once they are gone), or the runner stops: unpushed (main
// moved and the item does not replay over it) or stopping (anything else)
export type Shipped = 'shipped' | 'parked' | 'retried' | 'held' | 'unpushed' | 'stopping'

// What a check found wrong: which check, what the fix session is told and asked to do, the park's words after it, and
// the log
export type Wrong = { check: 'parse' | 'cargo' | 'docs' | 'tests' | 'covered' | 'pagetest'; said: string; todo: string; still: string; log: string }

// The parse check's, word for word as the bash said it
export const notParsing = (sha: string, bad: string[], log: string): Wrong => ({ check: 'parse',
  said: `Scripts of commit ${sha} do not parse (log: ${log}).`,
  todo: 'fix the syntax there and amend the commit there; run no tests (the tests job tests each release)',
  still: `it still does not parse after a fix session (${bad.slice(0, NAMED).join(' ')}; log ${log})`, log })

// The cargo check's: a commit under crates/ that cargo fmt, clippy, nextest or the doctests refuses
export const cargoFailing = (sha: string, bad: string[], log: string): Wrong => ({ check: 'cargo',
  said: `Cargo fails on commit ${sha} (${bad.join(' ')}; log: ${log}).`,
  todo: 'fix the code or the test there and amend the commit there; at the root run `$HOME/.cargo/bin/cargo fmt --check`, ' +
    'and `$HOME/.cargo/bin/cargo clippy --all-targets -- -D warnings` there; of the tests only the failing ones by name ' +
    '(`$HOME/.cargo/bin/cargo nextest run <name>`, a doctest `$HOME/.cargo/bin/cargo test --doc <name>`), never the whole suite: the check runs it again after you',
  still: `its cargo check still fails after a fix session (${bad.join(' ')}; log ${log})`, log })

// The docs check's
export const docsFailing = (sha: string, log: string): Wrong => ({ check: 'docs',
  said: `PR Watch's test_docs fails on commit ${sha} (log: ${log}).`,
  todo: 'fix the README or the docs there (the README stays short: the details go in docs/) and amend the commit ' +
    'there; run tests/run.sh test_docs there and no other test (the tests job tests each release)',
  still: `test_docs still fails after a fix session (log ${log})`, log })

// The changed files' tests check's
export const testsFailing = (sha: string, bad: string[], log: string): Wrong => ({ check: 'tests',
  said: `Tests of commit ${sha}'s changed files fail (${bad.slice(0, NAMED).join(' ')}; log: ${log}).`,
  todo: `fix the code or the test there and amend the commit there; run \`TEST_JOBS=4 tests/run.sh ${bad.join(' ')}\` ` +
    'there and no other test (the tests job tests each release)',
  still: `its changed files' tests still fail after a fix session (${bad.slice(0, NAMED).join(' ')}; log ${log})`, log })

// The coverage check's: a bug or tools commit that adds or changes a page test
export const pageTested = (sha: string, missing: string[]): Wrong => ({ check: 'pagetest',
  said: `Commit ${sha} adds or changes a page test (${missing.slice(0, NAMED).join(' ')}).`,
  todo: 'a bug or tools commit has no page test (WORK.md\'s Tests): take the browser:: tests out of these files, and move ' +
    `any plain test that must stay into a file without browser::; amend the commit there: ${missing.join(' ')}`,
  still: `it still adds or changes a page test after a fix session (${missing.slice(0, NAMED).join(' ')})`, log: '' })

// The coverage check's: a feature commit whose own tests leave code untested
export const uncovered = (sha: string, missing: string[]): Wrong => ({ check: 'covered',
  said: `Commit ${sha} is not fully covered by its own tests (${missing.slice(0, NAMED).join(' ')}${missing.length > NAMED ?
    ' ...' : ''}).`,
  todo: `a feature ships fully covered by its own tests: add Rust tests (crates/*/tests/ or dev/board-window/tests/) that ` +
    `fail without the change, for these: ${missing.join(' ')} (a dashboard/ui component is covered when a changed test ` +
    'names it by its file name); amend the commit there; run only the tests you added or changed there (the tests job ' +
    'tests each release)',
  still: `its tests still leave code untested after a fix session (${missing.slice(0, NAMED).join(' ')})`, log: '' })

// The fix session's task; <fix> and <dev>: the folders as the session names them (names.ts's shown)
export const fixPrompt = (wrong: Wrong, fix: string, dev: string) => `${wrong.said} You are a fresh pr-watch session ` +
  `started by the queue runner; nobody is watching. Read WORK.md's Rules for building. The commit is checked out in ` +
  `${fix}: ${wrong.todo}. Do not touch ${dev}: the next item is being built in it, nor ../pr-watch-work/dev or ` +
  '../pr-watch-work/bugs (the two runners build there). Never end your reply while something of yours runs. End with ' +
  'exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>.'

// <sha> checked, fixed once for each check that fails, pushed and released; <title>: its item's title as its build
// started ('': by its subject)
export async function ship(w: ShipWorld, sha: string, given = ''): Promise<Shipped> {
  settleLeft(w)                                     // an item an earlier ship put on main but did not mark
  const title = titleFor(w, sha, given)             // a restart has none: the recorded one
  if (title && w.itemDone?.(title, sha)) {          // shipped by another ship meanwhile: no check, no push
    w.say(`  ${short(sha)} not checked: its item is done with this commit`)
    return 'shipped'
  }
  noteShip(w, sha, title)
  const seen = itemSeen(w, title)
  const how = seen === null && parkedDuringBuild(w, sha, title) ? 'parked' : await shipChecked(w, sha, title, seen)
  if (how === 'parked') w.setFlight?.(null)
  return how
}

// Its item was parked while it was being built (itemChanged sees only a park during the ship; 2026-11-02 the docs sweep,
// parked mid-build, would have shipped): no check, no push, its build kept at refs/parked/<slug> for the unpark
function parkedDuringBuild(w: ShipWorld, sha: string, title: string) {
  const slug = title ? w.parkedSlug?.(title) : null
  if (!slug) return false
  w.markParked(slug, sha)
  w.say(`  ${short(sha)} not pushed: its item was parked during the build; its build is refs/parked/${slug}`)
  return true
}

async function shipChecked(w: ShipWorld, sha: string, title: string, seen: string | null): Promise<Shipped> {
  const fixed = new Map<Wrong['check'], boolean>() // the checks a fix session was started for: true when none is left
                                                    // to try (it ran on Opus, or it was the Opus retry)
  for (;;) {
    holdWhile(w)                                    // a ticket session waits for the Mac: no check starts, a re-check too
    const check = syntaxCheck(w, sha)
    if (check.timedOut) {                           // no syntax error: no fix session
      w.say(`  the parse check timed out on ${check.timedOut}: stopping`)
      return 'stopping'
    }
    const cargo = check.bad.length ? { bad: [], log: '' } : cargoCheck(w, sha)
    if (cargo === null) return 'stopping'
    let clean = !check.bad.length && !cargo.bad.length   // each check below runs only when the ones before it passed
    const docs = clean ? docsCheck(w, sha) : ''
    if (docs === null) return 'stopping'
    clean = clean && !docs
    const tested = clean ? changedTestsCheck(w, sha) : { bad: [], log: '' }
    if (tested === null) return 'stopping'
    clean = clean && !tested.bad.length
    const cover = clean ? coveredCheck(w, sha) : { missing: [], log: '' }
    clean = clean && !cover.missing.length
    const wrong = check.bad.length ? notParsing(sha, check.bad, check.log)
      : cargo.bad.length ? cargoFailing(sha, cargo.bad, cargo.log)
      : docs ? docsFailing(sha, docs)
      : tested.bad.length ? testsFailing(sha, tested.bad, tested.log)
      : cover.missing.length ? (w.lane ? pageTested(sha, cover.missing) : uncovered(sha, cover.missing)) : null
    if (!wrong) break
    const tried = fixed.get(wrong.check)
    if (tried) {
      if (park(w, sha, wrong.still, title)) return 'parked'
      w.say('  still failing after a fix session: stopping')
      return 'stopping'
    }
    const mend = (retry: boolean) => {
      w.fixTree(sha)
      return w.session(fixPrompt(wrong, shown(w.fix), shown(w.dev)), 'fix', { retry, over: () => itemEnded(w, sha, title, seen) !== null })
    }
    let end = await mend(tried === false)           // false: the first fix did not make it pass
    let last = tried === false || /opus/i.test(end.model)
    if (!last && !end.limited && !end.offline && !end.login && !end.credit && !end.result.startsWith('READY')) {
      w.say('  the fix session did not finish: one more, on Opus, high')
      end = await mend(true)
      last = true
    }
    const ended = end.stopped ? itemEnded(w, sha, title, seen) : null   // its wait for the session ended with the item
    if (ended) {
      w.say(`  ${short(sha)} ${ended === 'shipped' ? 'already shipped' : 'not shipped: its item was parked or dropped'} while it waited for a fix session`)
      return ended
    }
    fixed.set(wrong.check, last)
    if (end.result.startsWith('READY')) {
      sha = end.result.split(/\s+/)[1] || sha
      continue
    }
    if (end.limited || end.login || end.credit) {
      w.say(end.limited ? `  the usage limit stopped the fix session: the check ${end.limitWait.again}`
        : end.login ? '  the fix session was cut off (the login): the check again once it works'   // the login wait holds its start
        : '  the fix session was cut off (the API credit): the check again in 30 min')
      if (!end.login) w.sleep(end.limited ? end.limitWait.seconds : CUT_WAIT)
      fixed.delete(wrong.check)                     // it gets a fix session of its own again
      continue
    }
    const why = `the fix session did not finish (${end.result || 'no result line'}); log ${wrong.log}`
    return park(w, sha, why, title) ? 'parked' : 'stopping'
  }
  if (itemChanged(w, sha, title, seen)) return 'held'   // the branch stays; the item is neither shipped nor parked
  const each = shipEach(w, sha)                     // the tests runner's batch: a commit failing its tests is left out
  const landing = { ...w, shipped: (s: string) => {   // on main: the record says so before the release starts
    w.shipped(s)
    notePushed(w, s)
  } }
  const bugs = queued(w)                            // the feature runner: no push, no release while a bug waits
  if (each.sha && bugs) {
    w.say(`  ${short(each.sha)} not pushed: ${bugs} bugs queued`)
    return 'held'
  }
  if (each.sha && !(await pushAndRelease(landing, each.sha))) return 'unpushed'
  if (each.sha) markShipped(w, (each.shipped ?? [title || w.subject(each.sha)]).filter(Boolean), each.sha)
  for (const p of each.parks) if (!park(w, p.sha, p.why, p.title)) return 'stopping'
  for (const r of each.retries ?? []) if (!retryAlone(w, r.title, r.why)) return 'stopping'
  return each.sha ? 'shipped' : each.parks.length ? 'parked' : 'retried'
}
