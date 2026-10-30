// The switches' world (runner/ts/control.ts and restart.ts), read and written for real: the runners' tmux sessions
// (tmux.mjs), the files in state/, the pids the runners' sessions wrote in sessions/, queue.log, the clock.
import { appendFileSync, existsSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { clearMarks, setLaneMark } from './lanestate.mjs'
import { update } from './records.mjs'
import { tmuxWorld } from './tmux.mjs'
import { sleep } from './waitsworld.mjs'
import { readText, sayer } from './world.mjs'

const names = (dir) => {                            // the files in <dir>, in name order
  try {
    return readdirSync(dir).sort()
  } catch {
    return []
  }
}

// The pid files the runners' sessions wrote while they run: sessions/<answer>.pid
export const pidFiles = (t) => names(join(t, 'sessions')).filter((n) => n.endsWith('.pid')).map((n) => join(t, 'sessions', n))

// The runner whose own Pause holds that pid file's session: its <answer>.how's third line (session.ts)
const pausedBy = (pidFile) => (splitLines(readText(pidFile.replace(/\.pid$/, '.how')))[2] ?? '').trim()

// That process ended (SIGTERM, as bash's kill); one gone already is no trouble
export const end = (pid) => {
  try {
    process.kill(Number(pid))
  } catch {}
}

// The ControlWorld of runner/ts/control.ts
export function controlWorld(f) {
  const at = (name) => join(f.s, name)
  return {
    ...tmuxWorld,
    t: f.t,
    log: f.log,
    there: (name) => existsSync(at(name)),
    touch: (name) => {                              // as bash's touch: made, or its time now (a restart mark's age
      appendFileSync(at(name), '')                  // counts on the board)
      utimesSync(at(name), new Date(), new Date())
    },
    remove: (name) => rmSync(at(name), { force: true }),
    read: (name) => readText(at(name)),
    write: (name, text) => writeFileSync(at(name), text),
    update: (name, change) => update(at(name), {}, change),   // under a lock: two writers at once keep both
    markHere: (lane, title) => setLaneMark(f.s, lane, 'pause-here', title),
    append: (name, line) => appendFileSync(at(name), line + '\n'),
    named: (start) => names(f.s).filter((n) => n.startsWith(start)),
    forgetSeen: () => clearMarks(f.s, 'seen'),
    pids: (lane = '') => pidFiles(f.t).filter((p) => !lane || pausedBy(p) === lane).map((p) => readText(p).trim())
      .filter(Boolean),
    end,
    tail: (n) => splitLines(readText(f.log)).slice(-n),
    say: sayer(f),
    print: (line) => console.log(line),
    now: () => new Date(),
    board: process.env.PRW_BY === 'board',
    sleep,
  }
}
