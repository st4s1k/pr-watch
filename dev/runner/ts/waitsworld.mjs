// The waits' world (runner/ts/waits.ts), read for real: the holds (state/holds.json and state/STOPPED, by holds.ts) for the
// runner's lane (f.pauses), the health check (the tool health-check), the clock, a stop, the login wait (loginworld.mjs), the
// ticket sessions that wait for the Mac (macworld.mjs). Its folders: world.mjs's folders(). A runner's pass (the usage gate,
// the lock on origin, the VIP marks) is Rust's: board-window/src/loops/lane.rs.
import { readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { ALL, held, holdsRead, STOPPED } from '../../devboard/hooks/reader/holds.ts'
import { idOf } from '../../devboard/hooks/reader/lanetable.ts'
import { setWait } from './control.ts'
import { controlWorld } from './controlworld.mjs'
import { loginWorld } from './loginworld.mjs'
import { macWaits } from './macworld.mjs'
import { nap } from './waits.ts'
import { readText, sayer, tool } from './world.mjs'

// Waits <seconds> with nothing else to do: a runner has one thing at a time
export const sleep = (seconds) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, seconds * 1000)

const isFile = (path) => {                          // as bash's [ -f <path> ]
  try {
    return statSync(path).isFile()
  } catch {
    return false
  }
}

const maybe = (path) => {                           // a file's text, null when it is not there
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return null
  }
}

// The holds as they read now, new file and old ones (holds.ts); the Stop's record too
export const heldNow = (f) => holdsRead((name) => maybe(join(f.s, name)))

// The WaitsWorld of runner/ts/waits.ts. Your Pause holds a VIP item as any other: the VIP skips the automatic waits only
// (the usage gate, Bugs first); Stop and the health check hold as ever
export function waitsWorld(f) {
  return {
    stopped: () => readText(join(f.s, STOPPED)),
    paused: () => {                                 // the top Pause or the lane's own, read as they are: a Stop on top never hides one
      const { holds } = heldNow(f)
      return ALL in holds.paused || (!!f.pauses && idOf(f.pauses) in holds.paused)
    },
    came: (stop) => {                               // stop: a lane id (stopped by you or a rule), or STOPPED (the board's Stop)
      if (stop === '') return false
      if (stop === STOPPED) return isFile(join(f.s, STOPPED))
      if (f.tmux && isFile(join(f.s, `.restart-${f.tmux}`))) return true   // this runner's own restart: each builder ends at its own mark, though the other cleared the shared stop
      const { holds, stopped } = heldNow(f)
      return held(holds, stopped, stop).held === 'stopped'
    },
    waiting: (why) => {                             // this runner waits by a rule (control.ts's setWait); a loop has no lane
      if (f.pauses) setWait(controlWorld(f), idOf(f.pauses), why)
    },
    red: () => {                                    // green when health.json is younger than 90 s, else it checks now
      const ran = tool('health-check', '--cached', '90')
      return ran.ok ? null : ran.out
    },
    login: loginWorld(f),                           // state/login-failed and its probe (loginworld.mjs)
    macWaits,                                       // the ticket sessions that wait for the Mac (macworld.mjs)
    say: sayer(f),
    sleep,
  }
}

// The LoopWorld of runner/ts/waits.ts: the Stop as bash's [ -f ], Pause, a nap that Stop ends early
export function loopWorld(f) {
  const waits = waitsWorld(f)
  return { stopped: () => waits.came(STOPPED), paused: waits.paused, nap: (seconds) => nap(waits, seconds, STOPPED) }
}
