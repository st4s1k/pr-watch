// The tests job's world (runner/ts/testsloop.ts and suite.ts), read and written for real: git in ../pr-watch and
// ../pr-watch-test, tests/run.sh, the clocks, the switches in state/ and .tested-tag; the rest is the bug items' world
// (world.mjs). Its folders come from run-queue.sh, as ts passes them (runner/ts.sh).
import { spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, existsSync, mkdirSync, openSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { bugWorld, firstLine, FOLDERS, logLines, readText } from './world.mjs'

const SSH_NOISE = /post-quantum|store now|upgraded/   // the SSH warnings git passes on (common.sh's quiet_git)
const SLEPT = 'import time; c = time.clock_gettime; print(int(c(time.CLOCK_MONOTONIC) - c(time.CLOCK_UPTIME_RAW)))'

const git = (folder, ...args) => spawnSync('git', ['-C', folder, ...args], { encoding: 'utf8' })

const quietGit = (folder, ...args) => {               // what git says on the tmux pane, without the SSH warnings
  const ran = git(folder, ...args)
  const said = ((ran.stdout ?? '') + (ran.stderr ?? '')).split('\n').filter((l) => l && !SSH_NOISE.test(l))
  if (said.length) console.log(said.join('\n'))
}

// tests/run.sh's environment: the runner's own, without the folders ts handed to node (bash never passed them on)
const runEnv = (jobs) => {
  const env = { ...process.env, TEST_JOBS: String(jobs) }
  for (const k of FOLDERS) delete env[k]
  return env
}

// Waits <ms> with nothing else to do: the job has one thing at a time
const wait = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms)

// The TestsJobWorld of runner/ts/testsloop.ts
export function testsWorld(f) {
  const stopped = join(f.s, 'STOPPED')
  const testedTag = join(f.s, '.tested-tag')
  return {
    ...bugWorld(f),
    stopped: () => existsSync(stopped),
    paused: () => existsSync(join(f.s, 'PAUSED')),
    newestTag: () => {
      quietGit(f.repo, 'fetch', '-q', '--tags', 'origin')
      return newestRelease(git(f.repo, 'tag', '--sort=-v:refname').stdout ?? '')
    },
    commitOf: (tag) => (git(f.repo, 'rev-list', '-n1', tag).stdout ?? '').trim(),
    testedTag: () => readText(testedTag).trim(),
    tested: (tag) => writeFileSync(testedTag, tag + '\n'),
    nap: (seconds) => {                                 // 30 s at a time, as common.sh's nap; Stop ends it early
      for (let n = Math.ceil(seconds / 30); n > 0 && !existsSync(stopped); n--) wait(30000)
    },
    checkout: (sha) => {
      const ran = git(f.test, 'checkout', '-q', '--detach', sha)
      return ran.status === 0 ? '' : firstLine(ran.stderr ?? '') || 'git checkout failed'
    },
    changed: (sha) => splitLines(git(f.test, 'diff', '--name-only', 'origin/main', sha).stdout ?? ''),
    suiteLog: (sha) => join(f.t, 'sessions', `suite-${sha.slice(0, 7)}.log`),
    run: (tests, jobs, log) => {
      mkdirSync(dirname(log), { recursive: true })
      const out = openSync(log, 'w')
      let ran
      try {
        ran = spawnSync('tests/run.sh', tests, { cwd: f.test, env: runEnv(jobs), stdio: ['ignore', out, out] })
      } finally {
        closeSync(out)
      }
      if (ran.error) appendFileSync(log, `tests/run.sh: ${ran.error.message}\n`)   // it did not start: the log says why
      return logLines(log)
    },
    seconds: () => Date.now() / 1000,
    // Seconds this Mac has slept since boot: Python's clock that counts sleep minus the one that does not (node's own
    // clocks all count it: its hrtime is the Mac's continuous clock)
    slept: () => Number(spawnSync('/usr/bin/python3', ['-c', SLEPT], { encoding: 'utf8' }).stdout) || 0,
  }
}
