// The waits' world (runner/ts/waits.ts and pass.ts), read for real: state/STOPPED, state/PAUSED and the runner's own
// state/PAUSED-<lane> (f.pauses), the health check (runner/health.py), the clock, a loop's STOP file, the usage gate
// and its idle mark. Its folders: world.mjs's folders(). The lock's world: lockworld.mjs.
import { existsSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pauseFile } from '../../devboard/hooks/reader/watchlanes.ts'
import { nap } from './waits.ts'
import { python, pythonLogged, readText, sayer } from './world.mjs'

// Waits <seconds> with nothing else to do: a runner has one thing at a time
export const sleep = (seconds) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, seconds * 1000)

const isFile = (path) => {                          // as bash's [ -f <path> ]
  try {
    return statSync(path).isFile()
  } catch {
    return false
  }
}

// The WaitsWorld of runner/ts/waits.ts
export function waitsWorld(f) {
  return {
    stopped: () => readText(join(f.s, 'STOPPED')),
    paused: () => existsSync(join(f.s, 'PAUSED')) || (!!f.pauses && existsSync(join(f.s, pauseFile(f.pauses)))),
    came: (file) => file !== '' && isFile(file),
    red: () => {                                    // green when health.json is younger than 90 s, else it checks now
      const ran = python(join(f.t, 'runner', 'health.py'), '--cached', '90')
      return ran.ok ? null : ran.out
    },
    say: sayer(f),
    sleep,
  }
}

// The LoopWorld of runner/ts/waits.ts: state/STOPPED as bash's [ -f ], Pause, a nap that Stop ends early
export function loopWorld(f) {
  const waits = waitsWorld(f)
  const stopped = join(f.s, 'STOPPED')
  return { stopped: () => waits.came(stopped), paused: waits.paused, nap: (seconds) => nap(waits, seconds, stopped) }
}

// The PassWorld of runner/ts/pass.ts: the waits, the loop's STOP file (world.mjs's folders), the usage gate and the
// loop's idle mark in state/ (<idle>: .bugs-idle, .tools-idle)
export function passWorld(f, idle) {
  const mark = join(f.s, idle)
  return {
    ...waitsWorld(f),
    stop: f.stop,
    unstop: () => rmSync(f.stop, { force: true }),
    gate: () => pythonLogged(f.log, join(f.t, 'usage', 'usage.py'), '--gate').ok,   // its errors in queue.log
    gateFile: () => readText(join(f.s, 'gate.json')),   // the board's Gate box writes it
    idle: () => existsSync(mark),
    setIdle: (on) => (on ? writeFileSync(mark, '') : rmSync(mark, { force: true })),
  }
}
