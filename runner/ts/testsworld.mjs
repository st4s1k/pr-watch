// The tests job's world (runner/ts/testsloop.ts and suite.ts), read and written for real: git in ../pr-watch and
// ../pr-watch-test, tests/run.sh, the clocks, the switches in state/ and .tested-tag; the rest is the bug items' world
// (world.mjs). Its folders come from run-queue.sh, as ts passes them (runner/ts.sh).
import { spawnSync } from 'node:child_process'
import { appendFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { loopWorld } from './waitsworld.mjs'
import { bugWorld, firstLine, git, logLines, ownEnv, quietGit, readText, runInto } from './world.mjs'

const SLEPT = 'import time; c = time.clock_gettime; print(int(c(time.CLOCK_MONOTONIC) - c(time.CLOCK_UPTIME_RAW)))'

// The TestsJobWorld of runner/ts/testsloop.ts
export function testsWorld(f) {
  const testedTag = join(f.s, '.tested-tag')
  return {
    ...bugWorld(f),
    ...loopWorld(f),                                // Stop, Pause, the nap that Stop ends early
    newestTag: () => {
      quietGit(f.repo, 'fetch', '-q', '--tags', 'origin')
      return newestRelease(git(f.repo, 'tag', '--sort=-v:refname').stdout ?? '')
    },
    commitOf: (tag) => (git(f.repo, 'rev-list', '-n1', tag).stdout ?? '').trim(),
    testedTag: () => readText(testedTag).trim(),
    tested: (tag) => writeFileSync(testedTag, tag + '\n'),
    checkout: (sha) => {
      const ran = git(f.test, 'checkout', '-q', '--detach', sha)
      return ran.status === 0 ? '' : firstLine(ran.stderr ?? '') || 'git checkout failed'
    },
    changed: (sha) => splitLines(git(f.test, 'diff', '--name-only', 'origin/main', sha).stdout ?? ''),
    suiteLog: (sha) => join(f.t, 'sessions', `suite-${sha.slice(0, 7)}.log`),
    run: (tests, jobs, log) => {
      const ran = runInto(log, 'tests/run.sh', tests, { cwd: f.test, env: ownEnv({ TEST_JOBS: String(jobs) }) })
      if (ran.error) appendFileSync(log, `tests/run.sh: ${ran.error.message}\n`)   // it did not start: the log says why
      return logLines(log)
    },
    seconds: () => Date.now() / 1000,
    // Seconds this Mac has slept since boot: Python's clock that counts sleep minus the one that does not (node's own
    // clocks all count it: its hrtime is the Mac's continuous clock)
    slept: () => Number(spawnSync('/usr/bin/python3', ['-c', SLEPT], { encoding: 'utf8' }).stdout) || 0,
  }
}
