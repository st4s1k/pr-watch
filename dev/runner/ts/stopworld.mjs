// Stop and Start's world (runner/ts/stop.ts), read and written for real: the switches' world (controlworld.mjs) with
// its queue.log lines starting "stop: ", the processes alive, the runners' Claude sessions (ps), git in the build
// folders (keepwork.mjs), the queue saved (inbox.ts), tests-job.json, runner/tools-flight.py and the lock on origin
// (originlockworld.mjs).
import { spawnSync } from 'node:child_process'
import { rmSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { secs } from '../../devboard/hooks/reader/clock.ts'
import { saveWorld } from './buildworld.mjs'
import { controlWorld, pidFiles } from './controlworld.mjs'
import { saveQueue } from './inbox.ts'
import { keepWork } from './keepwork.mjs'
import { letGo } from './originlock.ts'
import { originLockWorld } from './originlockworld.mjs'
import { alive, python, readText, testsState } from './world.mjs'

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

// The StopWorld of runner/ts/stop.ts
export function stopWorld(f) {
  return {
    ...controlWorld({ ...f, tag: 'stop: ' }),
    work: f.work,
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
    freeOrigin: () => letGo(originLockWorld(f)),
  }
}
