// The watchdog's world (runner/ts/watchdog.ts), read and written for real: the switches' world (controlworld.mjs),
// state/STOPPED, queue.log's lines, the clock, a nap that Stop ends, the doctor session in ../pr-watch, run-queue.sh.
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { controlWorld } from './controlworld.mjs'
import { sessionIn } from './sessionworld.mjs'
import { loopWorld } from './waitsworld.mjs'
import { ownEnv, readText } from './world.mjs'

// The WatchWorld of runner/ts/watchdog.ts
export function watchWorld(f) {
  const loop = loopWorld(f)
  return {
    ...controlWorld(f),
    stopped: loop.stopped,
    lines: () => splitLines(readText(f.log)),
    seconds: () => Math.floor(Date.now() / 1000),
    nap: loop.nap,
    session: sessionIn(f, f.repo),
    runQueue: (args) => {                           // its words dropped, its errors on the tmux pane
      spawnSync(join(f.t, 'run-queue.sh'), args, { stdio: ['ignore', 'ignore', 'inherit'], env: ownEnv() })
    },
  }
}
