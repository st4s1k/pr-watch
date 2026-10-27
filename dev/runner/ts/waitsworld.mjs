// The waits' world (runner/ts/waits.ts and pass.ts), read for real: state/STOPPED, state/PAUSED and the runner's own
// state/PAUSED-<lane> (f.pauses), the health check (the tool health-check), the clock, a loop's STOP file, the usage gate
// and its idle mark, the ticket sessions that wait for the Mac (macworld.mjs). Its folders: world.mjs's folders(). The
// lock's world: lockworld.mjs.
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { roomAt } from '../../devboard/hooks/reader/lanes.ts'
import { BUGS, pauseFile, QUEUE, TESTFIX, TOOLS } from '../../devboard/hooks/reader/watchlanes.ts'
import { liveRequest, nowFile, parseNow } from './buildnow.ts'
import { codeStamp } from './codestamp.mjs'
import { controlWorld } from './controlworld.mjs'
import { askRestart } from './restart.ts'
import { askGate } from './gateask.mjs'
import { macWaits } from './macworld.mjs'
import { take } from './originlock.ts'
import { originLockWorld } from './originlockworld.mjs'
import { pauseHere } from './pauseat.ts'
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

// The lane's build-now request as it reads now ('' none): its text, so a new one changes what the gate's wait looks at
const nowText = (f) => (f.pauses ? readText(join(f.s, nowFile(f.pauses))) : '')

// The build-now calls of a loop's world (buildnow.ts): the lane's request while its item is queued (<names>: the queued
// item names, read at each call) and not being shipped (<shipping>: its title); started; gone. The one owner of the request's file
export function nowWorld(f, names, shipping) {
  const file = () => join(f.s, nowFile(f.pauses))
  return {
    nowItem: () => liveRequest({ read: (n) => readText(join(f.s, n)), remove: (n) => rmSync(join(f.s, n), { force: true }) },
      f.pauses, names(), shipping),
    nowStart: () => {
      const r = parseNow(readText(file()))
      if (r) writeFileSync(file(), JSON.stringify({ ...r, started: true }) + '\n')
    },
    nowClear: () => rmSync(file(), { force: true }),
  }
}

// The WaitsWorld of runner/ts/waits.ts. A build-now request that started (buildnow.ts), or the ship node of one
// (BUILD_NOW), is past the Pause: the lane's sessions run for that one build; Stop, the health check and the rest hold as ever
export function waitsWorld(f) {
  return {
    stopped: () => readText(join(f.s, 'STOPPED')),
    paused: () => process.env.BUILD_NOW !== '1' && !parseNow(nowText(f))?.started &&
      (existsSync(join(f.s, 'PAUSED')) || (!!f.pauses && existsSync(join(f.s, pauseFile(f.pauses))))),
    came: (file) => file !== '' && isFile(file),
    red: () => {                                    // green when health.json is younger than 90 s, else it checks now
      const ran = tool('health-check', '--cached', '90')
      return ran.ok ? null : ran.out
    },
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

const SESSIONS = { '': QUEUE, bugs: BUGS, testfix: TESTFIX, tools: TOOLS }   // by lane (world.mjs)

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
      const note = readFileSync(f.log).subarray(asked).toString().split('\n').reverse().find((l) => /^Build (paused|waits for room):/.test(l))
      return roomAt(note ?? '')
    },
    now: () => new Date(),
    gateFile: () => readText(join(f.s, 'gate.json')) + nowText(f),   // the board's Gate box writes it; a build-now request ends the wait too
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
