// The shipping's world (runner/ts/ship.ts, syntax.ts, docs.ts, push.ts, release.ts, rebase.ts, park.ts), read and
// written for real: git in ../pr-watch and its worktrees (the fix folder, ../pr-watch-work/ship, ../pr-watch-work/release, the
// park folder) with the merge drivers, rebase-resolve.sh, the parsers, tests/run.sh test_docs, parkitem.mjs,
// bin/release.sh, the ship lock, a Claude session in ../pr-watch. Its folders: world.mjs's folders().
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { queueBugs } from './bugitems.ts'
import { hold, noteOf } from './hold.ts'
import { lockWorld } from './lockworld.mjs'
import { macWaits } from './macworld.mjs'
import { parkItem } from './parkitem.mjs'
import { PARSE_SECONDS, parseFile } from './parsefile.mjs'
import { keepFailed, releaseLog } from './releaselog.mjs'
import { session } from './session.ts'
import { sessionWorld } from './sessionworld.mjs'
import { releaseClock } from './releasetime.mjs'
import { failedModules, JOBS, rerunOf } from './suite.ts'
import { sleep } from './waitsworld.mjs'
import { bugWorld, fillPrompt, git, gitOk as ok, gitOut as out, gitWithin, isDir, ownEnv, quietGit, runInto, runTests,
  sayer } from './world.mjs'

// The merge drivers a replay and a park pick with: the two runners' WORK.md lists, CHANGELOG.md and the test ratchet
// merge by themselves, docs pictures keep main's (runner/changelog.attributes)
const drivers = (t) => ['-c', `core.attributesFile=${t}/runner/changelog.attributes`,
  '-c', `merge.changelog.driver=${t}/run-queue.sh changelog-merge %O %A %B`, '-c', 'merge.keepmain.driver=true',
  '-c', `merge.workmd.driver=${t}/run-queue.sh workmd-merge %O %A %B`,
  '-c', `merge.ratchet.driver=${t}/run-queue.sh ratchet-merge %O %A %B`]

const PIN = 'Pinned: first (the maintainer, 2026-10-23: "yes add the release check")\n'

// The suite before a cut (the maintainer, 2026-10-23): every test module but the page tests, on <sha> in the release
// folder <rel> at 4 jobs; what fails is run again by name, as the tests job does. Its log: sessions/release-check-<sha7>.log
function checkMain(f, rel, sha, say) {
  const log = join(f.t, 'sessions', `release-check-${sha.slice(0, 7)}.log`)
  if (!isDir(rel)) ok(f.repo, 'worktree', 'add', '-q', '--detach', rel, sha)   // made at its first use (a new Mac's)
  ok(rel, 'checkout', '-q', '-f', '--detach', sha)
  if (!existsSync(join(rel, 'tests', 'run.sh'))) return { log, failed: [] }   // no suite there, nothing to check
  const modules = readdirSync(join(rel, 'tests')).filter((n) => /^test_.*\.py$/.test(n) && n !== 'test_pages.py')
    .map((n) => n.slice(0, -3))
  const run = (tests, out) => {
    runTests(out, rel, tests, { TEST_JOBS: String(JOBS) })
    return splitLines(readFileSync(out, 'utf8'))
  }
  say(`  release check: the suite on ${sha.slice(0, 7)}`)   // the watchdog times a Release from these lines
  const full = run(modules, log)
  if (full.some((l) => l.startsWith('ALL CHECKS PASSED'))) return { log, failed: [] }
  const failed = failedLines(full)
  say(`  release check: the rerun of ${failed.length} failed`)
  const again = run(rerunOf(failedModules(full), failed.map((l) => (l.split(/\s+/)[1] ?? '').replace(/:$/, ''))), log + '.rerun')
  return { log, failed: failedLines(again) }
}

// The ShipWorld of runner/ts/ship.ts; <end>: the file the ship beside the next build reads the answer from ('': none). A session that
// started (after its waits) writes its answer file's path there, so node failing after does not run it again
export function shipWorld(f, end = '') {
  const ship = f.work('ship')
  const rel = f.work('release')
  const park = f.work('park' + (f.lane ? `-${f.lane}` : ''))
  const lock = join(f.s, '.ship.lock')
  const cl = drivers(f.t)
  // <dir> a clean worktree of ../pr-watch at <sha>; what was left changed there dropped (the runner's own folder)
  const at = (dir, sha) => (isDir(dir)
    ? ok(dir, 'checkout', '-q', '-f', '--detach', sha) && ok(dir, 'reset', '-q', '--hard', sha)
    : ok(f.repo, 'worktree', 'add', '-q', '--detach', dir, sha))
  let held = f.held                                  // the lock this node holds, else its caller's (HELD)
  return {
    fix: f.fix,
    dev: f.dev,
    ship,
    park,
    say: sayer(f),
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
      if (isDir(f.fix)) git(f.fix, 'rebase', '--abort')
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
    docsLog: (sha) => join(f.t, 'sessions', `docs-${sha.slice(0, 7)}.log`),
    // the push and the release
    shipTree: () => {
      if (!isDir(ship)) git(f.repo, 'worktree', 'add', '-q', '--detach', ship, 'origin/main')
      git(ship, 'rebase', '--abort')
      git(ship, 'reset', '-q', '--hard')
    },
    push: (sha) => quietGit(f.repo, 'push', '-q', 'origin', `${sha}:main`),
    shipped: (sha) => writeFileSync(f.shipped, sha + '\n'),
    mainHead: () => out(f.repo, 'rev-parse', 'origin/main'),
    ...releaseClock(f.repo),
    newestTag: () => newestRelease(out(f.repo, 'tag', '--sort=-v:refname')),
    changelogAt: (sha) => git(f.repo, 'show', `${sha}:CHANGELOG.md`).stdout ?? '',
    check: (sha) => checkMain(f, rel, sha, sayer(f)),
    queueFailed: (version, log, failed) => {         // first in the tests runner's queue: the new ones stop the release
      const bugs = bugWorld(f)
      return queueBugs({ ...bugs, add: (item) => bugs.add({ ...item, text: item.text + PIN }) }, version, log, failed)
    },
    cut: (version, sha) => {                         // release.sh's tests: only that its head is <sha>
      if (held === lock) lockWorld(f).note(lock, noteOf({ who: f.who, what: `release ${version}` }))   // its step now
      if (!isDir(rel)) ok(f.repo, 'worktree', 'add', '-q', '--detach', rel, sha)   // made at its first use (a new Mac's)
      if (ok(rel, 'checkout', '-q', '-B', 'release-cut', sha)) ok(rel, 'branch', '-q', '--set-upstream-to=origin/main')
      return runInto(releaseLog(f.t, version), 'bin/release.sh', [version],   // (the tests job tests each release)
        { cwd: rel, env: ownEnv({ RELEASE_TESTS: `test "$(git rev-parse HEAD)" = ${sha}` }) }).status === 0
    },
    lastRed: () => {                                 // state/release-red.json: { sha, failed, at }
      try {
        return JSON.parse(readFileSync(join(f.t, 'state', 'release-red.json'), 'utf8'))
      } catch {
        return null
      }
    },
    markRed: (sha, failed) => {
      mkdirSync(join(f.t, 'state'), { recursive: true })
      writeFileSync(join(f.t, 'state', 'release-red.json'), JSON.stringify({ sha, failed, at: Math.floor(Date.now() / 1000) }))
    },
    keepFailed: (version) => keepFailed(releaseLog(f.t, version)),
    // the park
    subject: (sha) => out(f.repo, 'log', '-1', '--format=%s', sha),
    parkTree: () => at(park, 'origin/main'),
    baseCommits: (sha) => splitLines(out(f.repo, 'log', '--reverse', '--format=%H %s', `origin/main..${sha}`))
      .map((l) => ({ sha: l.slice(0, l.indexOf(' ')), subject: l.slice(l.indexOf(' ') + 1) })),
    keep: (sha) => {
      if (ok(park, ...cl, 'cherry-pick', sha)) return true
      if (!out(park, 'status', '--porcelain')) {     // there already
        git(park, 'cherry-pick', '--skip')
        return true
      }
      git(park, 'cherry-pick', '--abort')
      return false
    },
    parkItem: (subject, why, build, anyway) =>
      parkItem(join(park, 'WORK.md'), subject, why, build, join(f.t, 'parked'), anyway),
    markParked: (slug, sha) => {
      git(f.repo, 'update-ref', `refs/parked/${slug}`, sha)
    },
    commitParked: (name) => ok(park, 'commit', '-qam', `WORK.md: parked ${name}`)
      && quietGit(park, 'push', '-q', 'origin', 'HEAD:main'),
  }
}
