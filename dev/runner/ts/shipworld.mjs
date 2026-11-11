// The shipping's world (runner/ts/ship.ts, syntax.ts, docs.ts, push.ts, release.ts, rebase.ts, park.ts), read and
// written for real: git in ../pr-watch and its worktrees (the fix folder, ../pr-watch-work/ship, ../pr-watch-work/release, the
// park folder) with the merge drivers, rebase-resolve.sh, the parsers, tests/run.sh test_docs,
// bin/release.sh, the ship lock, a Claude session in ../pr-watch. Its folders: world.mjs's folders().
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { flakyTests, runCargo, takeCargoLock } from './cargoworld.mjs'
import { bugsWorld } from './bugswait.mjs'
import { hold, noteOf } from './hold.ts'
import { setLaneMark } from './lanestate.mjs'
import { lockWorld } from './lockworld.mjs'
import { macWaits } from './macworld.mjs'
import { PARSE_SECONDS, parseFile } from './parsefile.mjs'
import { endLeftovers } from './leftoversworld.mjs'
import { keepFailed, releaseLog } from './releaselog.mjs'
import { session } from './session.ts'
import { sessionWorld } from './sessionworld.mjs'
import { keepWork } from './keepwork.mjs'
import { releaseClock } from './releasetime.mjs'
import { failureLines } from './docs.ts'
import { failingOf, inTestsFolder, unimported } from './testbatch.ts'
import { partFile, slugOf } from './names.ts'
import * as queuedir from './queuedir.mjs'
import { titleOf } from './queuedir.ts'
import { moreParts } from './vip.ts'
import { sleep } from './waitsworld.mjs'
import { fillPrompt, git, gitOk as ok, gitOut as out, gitWithin, isDir, logLines, ownEnv, quietGit, runInto, runTests,
  sayer, targetSweep, testSweep, toolLogged } from './world.mjs'

// The merge drivers a replay picks with: CHANGELOG.md and the test ratchet merge by themselves, docs pictures keep
// main's (runner/changelog.attributes); the drivers are Rust's (board-window/src/cmds/mergedrivers.rs)
const drivers = (t) => ['-c', `core.attributesFile=${t}/runner/changelog.attributes`,
  '-c', `merge.changelog.driver=${t}/run-queue.sh changelog-merge %O %A %B`, '-c', 'merge.keepmain.driver=true',
  '-c', `merge.ratchet.driver=${t}/run-queue.sh ratchet-merge %O %A %B`]

// The ShipWorld of runner/ts/ship.ts; <end>: the file the ship beside the next build reads the answer from ('': none). A session that
// started (after its waits) writes its answer file's path there, so node failing after does not run it again.
// <queueLane>: the queue folder (app, bugs, tests, tools) a park looks in, when the board's park names a row's ('': the runner's own)
export function shipWorld(f, end = '', queueLane = '') {
  const fl = queueLane || laneBy('env', f.lane)?.folder || 'app'
  const ship = f.work('ship')
  const rel = f.work('release')
  const park = f.work('park' + (f.lane ? `-${f.lane}` : ''))
  const lock = join(f.s, '.ship.lock')
  const kindFile = join(f.s, '.release-kind')   // the bump the pushes since the newest tag asked for (release.ts)
  const flightFile = join(f.s, `shipping-${fl}.json`)   // the item in flight (shipmark.ts)
  const say = sayer(f)
  const cl = drivers(f.t)
  // <dir> a clean worktree of ../pr-watch at <sha>; what was left changed there dropped (the runner's own folder)
  const at = (dir, sha) => (isDir(dir)
    ? ok(dir, 'checkout', '-q', '-f', '--detach', sha) && ok(dir, 'reset', '-q', '--hard', sha)
    : ok(f.repo, 'worktree', 'add', '-q', '--detach', dir, sha))
  // the tests runner's batch: an item's tests in the fix folder; the ones still failing, null when no test ran
  function itemTests(tests, log) {
    const run = (names) => {
      const ran = runTests(log, f.fix, names, { TEST_JOBS: '4' })
      return existsSync(log) ? { lines: logLines(log), status: ran.status } : null
    }
    const first = run(tests)
    if (!first) return null
    const missing = unimported(first.lines)
    const fixed = tests.map((t) => inTestsFolder(t, missing))
    if (!fixed.some(Boolean)) return failingOf(tests, first.lines, first.status)
    const kept = tests.filter((t, i) => !fixed[i])   // the ones that imported the first time
    const again = run(fixed.filter(Boolean))          // the rest, under the name that imports
    const still = again && !unimported(again.lines).length ? failingOf(fixed.filter(Boolean), again.lines, again.status) : null
    const before = kept.length ? failingOf(kept, first.lines, first.status) : []
    return still === null && before === null ? null : [...(before ?? []), ...(still ?? [])]   // an import that still fails: not run
  }
  let held = f.held                                  // the lock this node holds, else its caller's (HELD)
  return {
    ...bugsWorld(f),
    fix: f.fix,
    dev: f.dev,
    lane: f.lane,
    ship,
    park,
    say,
    sleep,
    macWaits,                                        // the ticket sessions that wait for the Mac (macwait.ts)
    session: (task, label, opts) =>
      session(sessionWorld({ ...f, held }, f.repo, end), fillPrompt(task, f), label, opts),
    hold: (step) => {                                // its holder: this node, so a node that died lets go
      hold(lockWorld(f), lock, String(process.pid), { who: f.who, ...step })
      held = lock
    },
    letGo: () => {
      rmSync(lock, { recursive: true, force: true })
      held = f.held
    },
    // git in ../pr-watch and its worktrees
    fetch: () => quietGit(f.repo, 'fetch', '-q', 'origin'),
    isAncestor: (a, b) => ok(f.repo, 'merge-base', '--is-ancestor', a, b),
    mergeBase: (a, b) => out(f.repo, 'merge-base', a, b),
    resolve: (ref) => out(f.repo, 'rev-parse', ref),
    head: (dir) => out(dir, 'rev-parse', 'HEAD'),
    checkout: (dir, sha) => ok(dir, 'checkout', '-q', '--detach', sha),
    fixTree: (sha) => {
      // a doctor may be working here (2026-10-29): what is uncommitted goes on a stopped/ branch, not wiped
      const kept = keepWork(f.fix, 'fix', 'Left in the fix folder')
      if (kept) say(`kept what the fix folder had uncommitted: branch ${kept.branch}`)
      return at(f.fix, sha) && ok(f.fix, 'clean', '-fdq')   // no file a session left: test_docs reads the folder
    },
    rebase: (dir, sha, onto, from) => (ok(dir, 'checkout', '-q', '--detach', sha)
      && ok(dir, ...cl, 'rebase', '-q', ...(from ? ['--onto', onto, from] : [onto])))
      || spawnSync(join(f.t, 'runner', 'rebase-resolve.sh'), [dir], { stdio: ['ignore', 'inherit', 1] }).status === 0,
    conflicts: (dir) => splitLines(out(dir, 'diff', '--name-only', '--diff-filter=U')),
    abort: (dir) => {
      git(dir, 'rebase', '--abort')
    },
    // the parse check: its git reads 60 s at most each too (a timeout throws: the ship said failed and started again)
    changed: (sha) => splitLines(gitWithin(PARSE_SECONDS, f.repo, 'diff', '--name-only', `origin/main...${sha}`)
      .stdout ?? ''),
    fileAt: (sha, path) => {
      const shown = gitWithin(PARSE_SECONDS, f.repo, 'show', `${sha}:${path}`)
      return shown.status === 0 ? shown.stdout : null
    },
    parse: (parser, path, text) => parseFile(parser, path, text),
    syntaxLog: (sha) => join(f.t, 'sessions', `syntax-${sha.slice(0, 7)}.log`),
    write: (path, text) => {
      mkdirSync(dirname(path), { recursive: true })
      writeFileSync(path, text)
    },
    // the docs check: test_docs in the fix folder (fixTree put the commit there)
    testDocs: (log) => runTests(log, f.fix, ['test_docs']).status === 0,
    // the cargo check: fmt, clippy and test in the fix folder's workspace (fixTree put the commit there)
    cargo: (sha, log, locked) => {
      targetSweep(f.log, 'stamp', f.fix)
      try {
        return runCargo(f.fix, log, undefined, (run) => {
          locked(false)                                // fmt and clippy are done; the tests wait for the lock
          const free = takeCargoLock(f, `cargo tests of ${sha.slice(0, 7)}`, log)
          locked(true)
          try {
            return run()
          } finally {
            endLeftovers(f.fix, 'cargo check', sayer(f), f.t)   // its test binaries and what they started
            testSweep(f.log, f.fix)                    // and what the killed ones left in the temp folder
            free()
          }
        }, (tests) => flakyTests(f, sha, tests))
      } finally {
        targetSweep(f.log, 'used', f.fix)
      }
    },
    cargoLog: (sha) => join(f.t, 'sessions', `cargo-${sha.slice(0, 7)}.log`),
    itemTests,
    failLines: (log) => (existsSync(log) ? failureLines(logLines(log)) : []),
    // of these failing tests, the ones that fail on origin/main too (the fix folder put there); none when it cannot be
    failOnMain: (tests, log) => (isDir(f.fix) && at(f.fix, 'origin/main') && ok(f.fix, 'clean', '-fdq')
      ? itemTests(tests, log) ?? [] : []),
    itemsLog: (sha) => join(f.t, 'sessions', `items-${sha.slice(0, 7)}.log`),
    // the changed files' tests check: tests/changed.py per file in the fix folder, when the repo has it
    changedTests: (sha, files) => {
      if (!ok(f.repo, 'cat-file', '-e', `${sha}:tests/changed.py`)) return []
      if (isDir(f.fix)) git(f.fix, 'rebase', '--abort')
      if (!at(f.fix, sha) || !ok(f.fix, 'clean', '-fdq')) return null
      const py = 'import sys; sys.path.insert(0, "tests"); import changed; ' +
        'print("\\n".join(dict.fromkeys(t for p in sys.argv[1:] for t in changed.tests_of([p]) if t != "ALL")))'
      const ran = spawnSync('/usr/bin/python3', ['-c', py, ...files],
        { cwd: f.fix, encoding: 'utf8', env: { ...process.env, PYTHONDONTWRITEBYTECODE: '1' } })
      return ran.status === 0 ? splitLines(ran.stdout ?? '') : []
    },
    testsLog: (sha) => join(f.t, 'sessions', `tests-${sha.slice(0, 7)}.log`),
    docsLog: (sha) => join(f.t, 'sessions', `docs-${sha.slice(0, 7)}.log`),
    // the push and the release
    shipTree: () => {
      if (!isDir(ship)) git(f.repo, 'worktree', 'add', '-q', '--detach', ship, 'origin/main')
      git(ship, 'rebase', '--abort')
      git(ship, 'reset', '-q', '--hard')
    },
    push: (sha) => quietGit(f.repo, 'push', '-q', 'origin', `${sha}:main`),
    shipped: (sha) => setLaneMark(f.s, f.marks, 'shipped', sha + '\n'),
    mainHead: () => out(f.repo, 'rev-parse', 'origin/main'),
    ...releaseClock(f.repo),
    kindLeft: () => (existsSync(kindFile) ? readFileSync(kindFile, 'utf8').trim() : ''),   // the bump the pushes asked for
    keepKind: (kind) => (kind ? writeFileSync(kindFile, kind + '\n') : rmSync(kindFile, { force: true })),
    cut: (version, sha) => {                         // release.sh's tests: only that its head is <sha> (RELEASE_TESTS)
      if (held === lock) lockWorld(f).note(lock, noteOf({ who: f.who, what: `release ${version}` }))   // its step now
      if (!isDir(rel)) ok(f.repo, 'worktree', 'add', '-q', '--detach', rel, sha)   // made at its first use (a new Mac's)
      if (ok(rel, 'checkout', '-q', '-B', 'release-cut', sha)) ok(rel, 'branch', '-q', '--set-upstream-to=origin/main')
      return runInto(releaseLog(f.t, version), 'bin/release.sh', [version],   // (the tests job tests each release)
        { cwd: rel, env: ownEnv({ RELEASE_TESTS: `test "$(git rev-parse HEAD)" = ${sha}` }) }).status === 0
    },
    keepFailed: (version) => keepFailed(releaseLog(f.t, version)),
    // the park
    subject: (sha) => out(f.repo, 'log', '-1', '--format=%s', sha),
    baseCommits: (sha) => splitLines(out(f.repo, 'log', '--reverse', '--format=%H %s', `origin/main..${sha}`))
      .map((l) => ({ sha: l.slice(0, l.indexOf(' ')), subject: l.slice(l.indexOf(' ') + 1) })),
    markParked: (slug, sha) => {
      git(f.repo, 'update-ref', `refs/parked/${slug}`, sha)
    },
    queueAt: () => queuedir.items(fl).map((i) => ({ title: titleOf(i.text), text: i.text.trim() })),
    queueDone: (item, sha) => {                      // '' when marked or nothing more to try; else why it failed
      const names = queuedir.exact(fl, item)
      if (names.length !== 1) {                      // a try again cannot help: said, settled
        say(`  could not mark ${item} done: ${names.length ? `${names.length} queued items have that title` : 'no queued item has that title'}`)
        return ''
      }
      const part = partFile(f.s, fl, item)
      if (!existsSync(part) && moreParts(queuedir.items(fl).find((i) => i.name === names[0])?.text ?? '')) {
        say(`  '${item}' has parts left and its build wrote no part text: it stays queued`)   // not the last part
        return ''
      }
      if (existsSync(part)) {
        toolLogged(f.log, 'queuedir', 'replace', fl, names[0], part)
        rmSync(part, { force: true })
        return ''
      }
      const done = toolLogged(f.log, 'queuedir', 'done', fl, names[0], sha.slice(0, 7))
      return done.ok ? '' : 'the queue folder did not take it (see queue.log)'
    },
    itemDone: (title, sha) => {                      // in done/ with this commit: its sha, or its change is on main already
      const shas = queuedir.shippedShas(fl, title)
      if (!shas.length) return false
      const cherry = out(f.repo, 'cherry', 'origin/main', sha)
      return shas.some((s) => sha.startsWith(s)) || (cherry !== '' && !cherry.includes('+'))
    },
    parkedSlug: (title) => (queuedir.find(fl, title, 'parked', true) ? slugOf(title) : null),
    itemText: (item) => {                            // null when no queued item has that title (gone or parked)
      const names = queuedir.exact(fl, item)
      return names.length === 1 ? (queuedir.items(fl).find((i) => i.name === names[0])?.text ?? null) : null
    },
    flight: () => {
      try {
        return JSON.parse(readFileSync(flightFile, 'utf8'))
      } catch {
        return null
      }
    },
    setFlight: (record) => {
      if (record) writeFileSync(flightFile, JSON.stringify(record) + '\n')
      else rmSync(flightFile, { force: true })
    },
    queueRetry: (title, why) => {
      const name = queuedir.find(fl, title)
      return !!name && toolLogged(f.log, 'queuedir', 'retry', fl, name, why).ok
    },
    queueParked: (names, why, build) => {
      const name = names.map((n) => queuedir.find(fl, n)).find(Boolean)
      if (!name) return null
      const itemTitle = queuedir.titleIn(fl, name)
      const slug = slugOf(itemTitle)
      const note = build !== '-' ? `${why}; its build is refs/parked/${slug} (${build})` : why
      return toolLogged(f.log, 'queuedir', 'park', fl, name, note).ok ? { name: itemTitle, slug } : null
    },
  }
}
