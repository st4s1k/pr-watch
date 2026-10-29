// The waits' world (runner/ts/waits.ts and pass.ts), read for real: state/STOPPED, state/PAUSED and the runner's own
// state/PAUSED-<lane> (f.pauses), the health check (the tool health-check), the clock, a loop's STOP file, the usage gate
// and its idle mark, the login wait (loginworld.mjs), the ticket sessions that wait for the Mac (macworld.mjs). Its folders: world.mjs's folders(). The
// lock's world: lockworld.mjs.
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { roomAt } from '../../devboard/hooks/reader/lanes.ts'
import { LANE_IDS } from '../../devboard/hooks/reader/lanetable.ts'
import { BUGS, pauseFile, QUEUE, RUST, TESTFIX, TOOLS } from '../../devboard/hooks/reader/watchlanes.ts'
import { codeStamp } from './codestamp.mjs'
import { controlWorld } from './controlworld.mjs'
import { askRestart } from './restart.ts'
import { askGate } from './gateask.mjs'
import { loginWorld } from './loginworld.mjs'
import { macWaits } from './macworld.mjs'
import { take } from './originlock.ts'
import { originLockWorld } from './originlockworld.mjs'
import { pauseHere } from './pauseat.ts'
import { liveVip, vipDone, vipFile } from './vip.ts'
import { nap } from './waits.ts'
import { readText, sayer, tool, toolLogged } from './world.mjs'

// Waits <seconds> with nothing else to do: a runner has one thing at a time
export const sleep = (seconds) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, seconds * 1000)

const isFile = (path) => {                          // as bash's [ -f <path> ]
  try {
    return statSync(path).isFile()
  } catch {
    return false
  }
}

// The lane's VIP marks as they read now ('' none): their text, so a new mark changes what the gate's wait looks at
const moved = (f) => existsSync(join(f.s, LANE_IDS))   // the state files are named by the ids
const vipText = (f) => (f.pauses ? readText(join(f.s, vipFile(f.pauses, moved(f)))) : '')

// The VIP calls of a loop's world (vip.ts): the lane's first mark while its item is queued (<names>: the queued item
// names, read at each call) and not being shipped (<shipping>: its title); one item's mark gone. The one owner of the marks' file
export function vipWorld(f, names, shipping) {
  const files = { read: (n) => readText(join(f.s, n)), write: (n, t) => writeFileSync(join(f.s, n), t),
    remove: (n) => rmSync(join(f.s, n), { force: true }) }
  return {
    vipItem: () => liveVip(files, f.pauses, names(), shipping),
    vipDone: (item) => vipDone(files, f.pauses, item),
  }
}

// The WaitsWorld of runner/ts/waits.ts. Your Pause holds a VIP item as any other: the VIP skips the automatic waits only
// (the usage gate, Bugs first); Stop and the health check hold as ever
export function waitsWorld(f) {
  return {
    stopped: () => readText(join(f.s, 'STOPPED')),
    paused: () => existsSync(join(f.s, 'PAUSED')) || (!!f.pauses && existsSync(join(f.s, pauseFile(f.pauses, moved(f))))),
    came: (file) => file !== '' && isFile(file),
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

// The LoopWorld of runner/ts/waits.ts: state/STOPPED as bash's [ -f ], Pause, a nap that Stop ends early
export function loopWorld(f) {
  const waits = waitsWorld(f)
  const stopped = join(f.s, 'STOPPED')
  return { stopped: () => waits.came(stopped), paused: waits.paused, nap: (seconds) => nap(waits, seconds, stopped) }
}

const SESSIONS = { '': QUEUE, bugs: BUGS, testfix: TESTFIX, tools: TOOLS, rust: RUST }   // by lane (world.mjs)

// The PassWorld of runner/ts/pass.ts: the waits, the loop's STOP file (world.mjs's folders), the usage gate (room for
// the next build: gateask.mjs), the lock on origin (originlockworld.mjs) and the loop's idle mark in state/ (<idle>: .bugs-idle, .tools-idle), its code's stamp and its restart
export function passWorld(f, idle) {
  const mark = join(f.s, idle)
  const waits = waitsWorld(f)
  let asked = 0                                     // queue.log's size before the gate's last ask: its note came after
  return {
    ...waits,
    stop: f.stop,
    unstop: () => rmSync(f.stop, { force: true }),
    gate: () => askGate(f, waits, (figures) => {      // the usage tool's errors in queue.log
      asked = statSync(f.log, { throwIfNoEntry: false })?.size ?? 0
      return toolLogged(f.log, 'usage', '--gate', ...figures).ok
    }),
    room: () => {                                   // the room time in the note that ask left, as the board reads it
      const log = readFileSync(f.log)
      const text = log.subarray(asked > log.length ? 0 : asked).toString()     // a log moved at midnight starts over
      const note = text.split('\n').reverse().find((l) => /^Build (paused|waits for room):/.test(l))
      return roomAt(note ?? '')
    },
    now: () => new Date(),
    gateFile: () => readText(join(f.s, 'gate.json')) + vipText(f),   // the board's Gate box writes it; a new VIP mark ends the wait too
    lock: () => take(originLockWorld(f)),
    idle: () => existsSync(mark),
    setIdle: (on) => (on ? writeFileSync(mark, '') : rmSync(mark, { force: true })),
    code: () => codeStamp(f.t),
    restartMe: () => askRestart(controlWorld(f), [SESSIONS[f.lane ?? ''] ?? QUEUE]),   // this runner's own session
    pauseHere: (item) => !!f.pauses && pauseHere({ read: (name) => readText(join(f.s, name)),
      write: (name, text) => writeFileSync(join(f.s, name), text), remove: (name) => rmSync(join(f.s, name), { force: true }),
      say: waits.say, now: () => new Date() }, f.pauses, item),
  }
}
