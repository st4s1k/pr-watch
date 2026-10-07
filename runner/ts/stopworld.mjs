// Stop and Start's world (runner/ts/stop.ts), read and written for real: the switches' world (controlworld.mjs) with
// its queue.log lines starting "stop: ", the processes alive, the runners' Claude sessions (ps), git in the build
// folders, the queue saved (inbox.ts), tests-job.json and runner/tools-flight.py.
import { spawnSync } from 'node:child_process'
import { rmSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { secs } from '../../devboard/hooks/reader/clock.ts'
import { saveWorld } from './buildworld.mjs'
import { controlWorld, pidFiles } from './controlworld.mjs'
import { saveQueue } from './inbox.ts'
import { alive, fileStamp, git, gitOk, gitOut, isDir, python, readText, testsState } from './world.mjs'

// <file>'s pid is still the runner's session: a "claude -p" that started before the file was written (a pid used
// again later is someone else's)
function ours(file, pid) {
  if (!/^\d+$/.test(pid)) return false
  const ps = (spawnSync('ps', ['-o', 'etime=,command=', '-p', pid], { encoding: 'utf8' }).stdout ?? '').trim()
  const [, etime = '', command = ''] = ps.match(/^(\S+)\s+(.*)$/) ?? []
  if (!/^claude -p |\/claude -p /.test(command)) return false
  const age = Math.floor((Date.now() - statSync(file).mtimeMs) / 1000)
  return secs(etime) >= age - 2
}

// What a build left uncommitted in <dir> goes on a new branch stopped/<name>-<time> made at its HEAD; the folder is
// left clean for the next build. null: no folder, or nothing to keep
function keepWork(dir, name) {
  if (!isDir(dir)) return null
  git(dir, 'rebase', '--abort')                     // a rebase settled halfway: its commit stays as it was
  if (!gitOut(dir, 'status', '--porcelain')) return null
  const branch = `stopped/${name}-${fileStamp(new Date())}`
  const ok = gitOk(dir, 'checkout', '-q', '-b', branch) && gitOk(dir, 'add', '-A')
    && gitOk(dir, 'commit', '-q', '--no-verify', '-m', 'Stopped by you: what the session left uncommitted')
  git(dir, 'checkout', '-q', '--detach')
  return { branch, ok }
}

// The StopWorld of runner/ts/stop.ts
export function stopWorld(f) {
  return {
    ...controlWorld({ ...f, tag: 'stop: ' }),
    workspace: f.w,
    alive,
    takeSessions: () => {
      const left = []
      for (const file of pidFiles(f.t)) {
        const pid = readText(file).trim()
        if (ours(file, pid)) left.push(pid)
        rmSync(file, { force: true })
      }
      return left
    },
    keepWork,
    saveQueue: (base) => {
      saveQueue(saveWorld(f), base)
    },
    testsOff: () => testsState(join(f.s, 'tests-job.json'), 'off', '', ''),
    clearFlight: () => {
      python(join(f.t, 'runner', 'tools-flight.py'), 'clear')
    },
  }
}
