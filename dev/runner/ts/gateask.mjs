// A runner's ask at the usage gate before its next build (devboard/hooks/gateroom.ts): run-queue.sh usage --gate with that
// build's cost and what the other runners' builds still spend, from the dev board's own read (devboard/progress.mjs
// --peek --json), so the runners and the board never differ. The runners ask one at a time (state/.gate-ask), and one
// the gate lets go leaves a claim (state/.gate-claims.json) that the others count until its build shows: three runners
// woken at once never all start. A read that fails is said and the gate looks at the week alone; with builds may use the whole
// week (gate.json's mode) there is no read.
import { spawnSync } from 'node:child_process'
import { mkdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { gateRoom } from '../../devboard/hooks/gateroom.ts'
import { modeOf } from '../../devboard/hooks/reader/gatemode.ts'
import { ownEnv, readText } from './world.mjs'

const READ_MS = 60000                               // the board's whole read, at most
const STALE_MS = 3 * 60000                          // an ask's lock older than this: its runner died mid-ask
const LOOK = 1                                      // seconds between two looks at a lock another runner holds

// The board's read now, null when it failed
function boardRead(f) {
  const ran = spawnSync(process.execPath, [join(f.t, 'devboard', 'progress.mjs'), '--peek', '--json'],
    { encoding: 'utf8', timeout: READ_MS, maxBuffer: 256 * 1024 * 1024, stdio: ['ignore', 'pipe', 'ignore'], env: ownEnv({}) })
  try {
    return ran.status === 0 ? JSON.parse(ran.stdout) : null
  } catch {
    return null
  }
}

// A JSON object in state/, {} when there is none or it cannot be read
function stateJson(f, name) {
  try {
    const read = JSON.parse(readText(join(f.s, name)) || '{}')
    return read && typeof read === 'object' && !Array.isArray(read) ? read : {}
  } catch {
    return {}
  }
}

// The runner's claim kept when the gate let it go with an item, else taken away; <ok> back
function settle(f, ok, claim) {
  const claims = stateJson(f, '.gate-claims.json')
  claims[f.pauses] = ok && claim ? claim : undefined
  try {
    writeFileSync(join(f.s, '.gate-claims.json'), JSON.stringify(claims))
  } catch {}
  return ok
}

// <run> while this runner holds the ask's lock; a lock left by a runner that died is taken over
function inTurn(f, w, run) {
  const lock = join(f.s, '.gate-ask')
  for (;;) {
    try {
      mkdirSync(lock)
      break
    } catch (err) {
      if (err.code !== 'EEXIST') return run()       // no state/ to lock in: on its own
    }
    const at = statSync(lock, { throwIfNoEntry: false })?.mtimeMs
    if (at !== undefined && Date.now() - at > STALE_MS) rmSync(lock, { recursive: true, force: true })
    else w.sleep(LOOK)
  }
  try {
    return run()
  } finally {
    rmSync(lock, { recursive: true, force: true })
  }
}

// The usage gate's answer for the runner of <f>'s lane (world.mjs's folders: f.pauses), <ask>(figures) asking it; <w>: the
// runner's say and sleep (waitsworld.mjs)
export function askGate(f, w, ask) {
  if (modeOf(stateJson(f, 'gate.json')) === 'whole') {   // builds never wait: no tool to start (one that failed to start under load parked the bug runner, 2026-10-27)
    rmSync(join(f.s, 'gate-held.json'), { force: true })   // what the usage tool did for this mode
    return settle(f, true, null)
  }
  return inTurn(f, w, () => {
    const d = boardRead(f)
    if (!d) w.say('the usage gate could not read the dev board: it looks at the week alone this time')
    const room = d ? gateRoom(d, f.pauses, stateJson(f, '.gate-claims.json'), new Date()) : { args: [], claim: null }
    return settle(f, ask(room.args), room.claim)
  })
}
