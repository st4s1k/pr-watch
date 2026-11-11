// The waits' world (runner/ts/waits.ts and pass.ts), read for real: the holds (state/holds.json and state/STOPPED, by
// holds.ts) for the runner's lane (f.pauses), the health check (the tool health-check), the clock, a stop, the usage gate
// and its idle mark, the login wait (loginworld.mjs), the ticket sessions that wait for the Mac (macworld.mjs). Its folders: world.mjs's folders(). The
// lock's world: lockworld.mjs.
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ALL, held, holdsRead, oldPauseAt, STOPPED } from '../../devboard/hooks/reader/holds.ts'
import { roomAt } from '../../devboard/hooks/reader/lanes.ts'
import { idOf, LANE_IDS } from '../../devboard/hooks/reader/lanetable.ts'
import { BUGS, QUEUE, REFACTOR, TESTFIX, TOOLS } from '../../devboard/hooks/reader/watchlanes.ts'
import { codeStamp } from './codestamp.mjs'
import { askRestart, setHold, setWait } from './control.ts'
import { controlWorld } from './controlworld.mjs'
import { askGate } from './gateask.mjs'
import { loginWorld } from './loginworld.mjs'
import { macWaits } from './macworld.mjs'
import { pauseHere } from './pauseat.ts'
import { laneMark } from './lanestate.mjs'
import { doneIds, filesIn, partTexts } from './item.mjs'
import { titleOf } from '../../devboard/hooks/reader/item.ts'
import { unmet } from '../../devboard/hooks/reader/needwait.ts'
import { liveVip, marks, VIP_LANES, vipDone, vipFile } from './vip.ts'
import { lifted } from './vipneeds.ts'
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

const maybe = (path) => {                           // a file's text, null when it is not there
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return null
  }
}

// The holds as they read now, new file and old ones (holds.ts); the Stop's record too
export const heldNow = (f) => holdsRead((name) => maybe(join(f.s, name)))

// The lane's VIP marks as they read now ('' none): their text, so a new mark changes what the gate's wait looks at
const moved = (f) => existsSync(join(f.s, LANE_IDS))   // the state files are named by the ids
const vipText = (f) => (f.pauses ? readText(join(f.s, vipFile(f.pauses, moved(f)))) : '')

// The VIP calls of a loop's world (vip.ts, vipneeds.ts): the lane's first VIP item whose needs are done, a mark or an item a
// mark needs (any lane, all the way down); one item's mark gone. <queued>: the lane's queued items { name, text }, read
// at each call; <shipping>: is that title being shipped. The one owner of the marks' file
export function vipWorld(f, queued, shipping) {
  const files = { read: (n) => readText(join(f.s, n)), write: (n, t) => writeFileSync(join(f.s, n), t),
    remove: (n) => rmSync(join(f.s, n), { force: true }) }
  const vipItem = () => {
    const mine = queued()
    liveVip(files, f.pauses, mine.map((i) => i.name), shipping)   // drops the marks whose item left
    const own = marks(files, f.pauses)
    const marked = [...own.map((m) => m.item), ...Object.keys(VIP_LANES).filter((l) => l !== f.pauses).flatMap((l) => marks(files, l).map((m) => m.item))]
    if (!marked.length) return null
    const root = join(f.t, 'queue')
    const texts = new Map()
    for (const lane of Object.values(VIP_LANES)) for (const i of filesIn(root, join(root, lane.folder))) texts.set(i.name, i.text)
    const done = doneIds(root)
    for (const id of lifted(marked, texts, done)) {
      const item = mine.find((i) => i.name === id)
      if (!item || unmet(item.text, done, partTexts(root, [item])).length || shipping(titleOf(item.text))) continue
      return own.find((m) => m.item === id) ?? { item: id, title: titleOf(item.text), who: 'a VIP needs it', at: '' }
    }
    return null
  }
  return { vipItem, vipDone: (item) => vipDone(files, f.pauses, item, queued().find((i) => i.name === item)?.text) }
}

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

const SESSIONS = { '': QUEUE, bugs: BUGS, testfix: TESTFIX, tools: TOOLS, refactor: REFACTOR }   // by lane (world.mjs)

// The PassWorld of runner/ts/pass.ts: the waits, the loop's STOP file (world.mjs's folders), the usage gate (room for
// the next build: gateask.mjs), the lock on origin (the tool origin-lock) and the loop's idle mark in state/ (<idle>: .bugs-idle, .tools-idle), its code's stamp and its restart
export function passWorld(f, idle) {
  const mark = join(f.s, idle)
  const waits = waitsWorld(f)
  let asked = 0                                     // queue.log's size before the gate's last ask: its note came after
  return {
    ...waits,
    stop: f.stop,
    unstop: () => setHold(controlWorld(f), 'stopped', f.stop, ''),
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
    lock: () => {                                   // the lock on origin (prw-dev run origin-lock take): '' when this Mac holds it, else why not
      const ran = tool('origin-lock', 'take')
      return ran.ok ? ran.out : 'the lock on origin could not be asked: prw-dev did not run'   // so no build starts
    },
    idle: () => existsSync(mark),
    setIdle: (on) => (on ? writeFileSync(mark, '') : rmSync(mark, { force: true })),
    code: () => codeStamp(f.t),
    restartMe: () => askRestart(controlWorld(f), [SESSIONS[f.lane ?? ''] ?? QUEUE]),   // this runner's own session
    pauseHere: (item) => !!f.pauses && pauseHere({ mark: () => (laneMark(f.s, f.pauses, 'pause-here') || readText(join(f.s, oldPauseAt(f.pauses)))).trim(),
      waiting: () => heldNow(f).holds.waiting[idOf(f.pauses)] ?? '', setWait: (why) => waits.waiting(why), say: waits.say,
      sleep: waits.sleep }, item),
  }
}
