// The tests job's world (runner/ts/testsloop.ts, checkout.ts, suite.ts and testpick.ts), read and written for real: git
// in ../pr-watch and ../pr-watch-work/test and its index.lock (gitlock.mjs), what a run takes (pickworld.mjs),
// cargo nextest (stopped while a ticket session waits for the Mac: macworld.mjs), the clocks, the switches in state/,
// .tested-tag, .changed-since and .night-ran, its code's stamp and its start again in its own tmux pane, the SonarQube
// look (sonarworld.mjs); the rest is
// the bug items' world (world.mjs). Its folders: world.mjs's folders().
import { spawnSync } from 'node:child_process'
import { appendFileSync, existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { iso, isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { nextestFilter } from './cargo.ts'
import { CARGO, takeCargoLock } from './cargoworld.mjs'
import { codeStamp } from './codestamp.mjs'
import { TESTS, testsCommand } from './control.ts'
import { indexLock, unlock } from './gitlock.mjs'
import { macWaits, runYielding } from './macworld.mjs'
import { waiting } from './macwait.ts'
import { pickWorld } from './pickworld.mjs'
import { rustRoot } from './rustroot.mjs'
import { loopWorld } from './waitsworld.mjs'
import { sonarWorld } from './sonarworld.mjs'
import { vendorWorld } from './vendorworld.mjs'
import { bugWorld, firstLine, git, isDir, macSlept, noRunner, quietGit, readText, targetSweep, testSweep } from './world.mjs'

// One cargo nextest run of the checkout <f.test> into <log>, under the cargo lock (one full suite at a time on this Mac,
// DECISIONS): <packages> (null: the workspace), or just the tests <names> (none: all); with no names, the doctests too.
// { status, lines } (the first status that is not 0), or { yielded } when a ticket session's wait stopped it
async function runCargo(f, pkgs, packages, names, jobs, log, waits) {
  mkdirSync(dirname(log), { recursive: true })
  const root = rustRoot(f.test)
  if (!existsSync(CARGO)) {
    writeFileSync(log, `${CARGO}: not found\n`)
    return { status: 127, lines: [`${CARGO}: not found`] }
  }
  const free = takeCargoLock(f, `tests job run of ${log.match(/suite-(\w+)/)?.[1] ?? 'a release'}`, log)
  const whole = !packages && !names.length          // only a whole run sweeps: a part would delete what the rest uses
  if (whole) targetSweep(f.log, 'stamp', f.test)
  try {
    const scope = packages ? packages.flatMap((p) => ['-p', p]) : ['--workspace']
    const filter = names.length ? ['-E', names.map(nextestFilter).join(' | ')] : []
    const nextest = [CARGO, 'nextest', 'run', '--no-fail-fast', '--test-threads', String(jobs), ...scope, ...filter]
    const ran = await runYielding(log, root, nextest, {}, waits)
    if ('yielded' in ran || names.length || ran.status === 127) return ran
    const libs = packages?.filter((p) => pkgs?.find((k) => k.name === p)?.lib)
    const docs = libs ? libs.flatMap((p) => ['-p', p]) : ['--workspace']
    if (!docs.length) return ran
    const doc = await runYielding(log, root, [CARGO, 'test', '--doc', ...docs], {}, waits, { append: true })
    if ('yielded' in doc) return doc
    return { status: ran.status || doc.status, lines: doc.lines }
  } finally {
    if (whole) targetSweep(f.log, 'used', f.test)
    testSweep(f.log, f.test)                          // what killed test processes left in the temp folder
    free()
  }
}

// The TestsJobWorld of runner/ts/testsloop.ts
export function testsWorld(given) {
  const f = noRunner(given)
  const testedTag = join(f.s, '.tested-tag')
  const base = join(f.s, '.changed-since')         // the release a changed run counts its files from
  const nightRan = join(f.s, '.night-ran')         // when the last night's run ended, this Mac's time
  const w = {
    ...bugWorld(f),
    ...pickWorld(f.test),
    ...sonarWorld(f),                               // the SonarQube look after a run
    ...vendorWorld(f),                              // the bundled files' look after a run (OSV-Scanner)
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
    macWaits,                                        // the ticket sessions that wait for the Mac: a run is stopped for them
    run: (packages, names, jobs, log) => runCargo(f, w.packages(), packages, names, jobs, log, () => waiting(w)),
    seconds: () => Date.now() / 1000,
    slept: () => macSlept(f.s) ?? 0,                // seconds this Mac has slept since it started, dark wake too
    code: () => codeStamp(f.t),
    again: () => {                                  // its pane's process ended and the job started in it afresh
      spawnSync('tmux', ['respawn-pane', '-k', '-t', TESTS, testsCommand(f.t)], { stdio: 'ignore' })
    },
  }
  return w
}
