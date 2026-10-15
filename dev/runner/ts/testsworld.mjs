// The tests job's world (runner/ts/testsloop.ts, checkout.ts, suite.ts and testpick.ts), read and written for real: git
// in ../pr-watch and ../pr-watch-work/test and its index.lock (gitlock.mjs), what a run takes (pickworld.mjs),
// tests/run.sh, the clocks, the switches in state/, .tested-tag, .changed-since and .night-ran; the rest is the bug items' world
// (world.mjs). Its folders: world.mjs's folders().
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { iso, isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { indexLock, unlock } from './gitlock.mjs'
import { pickWorld } from './pickworld.mjs'
import { loopWorld } from './waitsworld.mjs'
import { bugWorld, firstLine, git, isDir, logLines, macSlept, noRunner, quietGit, readText, runTests } from './world.mjs'

// The TestsJobWorld of runner/ts/testsloop.ts
export function testsWorld(given) {
  const f = noRunner(given)
  const testedTag = join(f.s, '.tested-tag')
  const base = join(f.s, '.changed-since')         // the release a changed run counts its files from
  const nightRan = join(f.s, '.night-ran')         // when the last night's run ended, this Mac's time
  return {
    ...bugWorld(f),
    ...pickWorld(f.test),
    ...loopWorld({ ...f, pauses: 'tests' }),        // Stop, Pause (the top line's or its own), the nap Stop ends early
    newestTag: () => {
      quietGit(f.repo, 'fetch', '-q', '--tags', 'origin')
      return newestRelease(git(f.repo, 'tag', '--sort=-v:refname').stdout ?? '')
    },
    commitOf: (tag) => (git(f.repo, 'rev-list', '-n1', tag).stdout ?? '').trim(),
    testedTag: () => readText(testedTag).trim(),
    tested: (tag) => writeFileSync(testedTag, tag + '\n'),
    base: () => readText(base).trim(),
    counted: (tag) => writeFileSync(base, tag + '\n'),
    nightRan: () => iso(readText(nightRan).trim()),
    ranTheNight: (at) => writeFileSync(nightRan, isoSeconds(at) + '\n'),
    checkout: (sha) => {                             // the folder made at its first use (a new Mac's)
      if (!isDir(f.test)) git(f.repo, 'worktree', 'add', '-q', '--detach', f.test, sha)
      const ran = git(f.test, 'checkout', '-q', '--detach', sha)
      return ran.status === 0 ? '' : firstLine(ran.stderr ?? '') || 'git checkout failed'
    },
    indexLock: () => indexLock(f.test),
    unlock: () => unlock(f.test),
    suiteLog: (sha) => join(f.t, 'sessions', `suite-${sha.slice(0, 7)}.log`),
    run: (tests, jobs, log) => {
      runTests(log, f.test, tests, { TEST_JOBS: String(jobs) })
      return logLines(log)
    },
    seconds: () => Date.now() / 1000,
    slept: () => macSlept(f.s) ?? 0,                // seconds this Mac has slept since it started, dark wake too
  }
}
