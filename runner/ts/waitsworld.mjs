// The waits' world (runner/ts/waits.ts), read for real: state/STOPPED and state/PAUSED, the health check
// (runner/health.py), the clock. Its folders come from the runner, as ts passes them (runner/ts.sh). The lock's
// world: lockworld.mjs.
import { existsSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { nap } from './waits.ts'
import { python, readText, sayer } from './world.mjs'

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
    paused: () => existsSync(join(f.s, 'PAUSED')),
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
