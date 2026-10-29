// What run-queue.sh health reads (runner/ts/devhealth.ts's Facts), for real and read only: the switches in state/, the
// tmux sessions, the watchdog's last look, queue.log, the maintainer's last look at the board, state/health.json, the
// queue folders' counts, and the board's own read (progress.mjs --peek --json: --peek never moves the maintainer's look).
// The board first, tmux and the folders right after: they change least in between.
import { spawnSync } from 'node:child_process'
import { readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { iso } from '../../devboard/hooks/reader/clock.ts'
import { RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { LANES } from '../../devboard/hooks/reader/watchlanes.ts'
import { WATCHDOG } from './control.ts'
import { pastLines } from './logrotateworld.mjs'
import { folder } from './queuedir.mjs'
import { tmuxWorld } from './tmux.mjs'
import { readJson, readText } from './world.mjs'

const SWITCH = /^(STOPPED|PAUSED(-.+)?|STOP(-.+)?|\.off-.+|\.restart-.+|\.lane-ids)$/   // the files in state/ that stop, pause or turn off, and the mark of their names
const QUEUE_FOLDERS = RUNNERS.map((r) => r.folder)

// The board's data, else why not (its first line on stderr)
function boardOf(f) {
  const ran = spawnSync(process.execPath, ['--no-warnings', join(f.t, 'devboard', 'progress.mjs'), '--peek', '--json'],
    { encoding: 'utf8', timeout: 60000, maxBuffer: 1 << 28 })
  try {
    if (ran.status === 0) return JSON.parse(ran.stdout)
  } catch {
    // not JSON: said below
  }
  return (ran.stderr ?? '').split('\n').find((l) => l.trim()) || `progress.mjs ended with ${ran.status ?? ran.error?.message}`
}

const mtime = (path) => {
  try {
    return statSync(path).mtime
  } catch {
    return null
  }
}

const waiting = (lane) => {                         // the pairs' JSON files in dev/queue/<lane>/
  try {
    return readdirSync(folder(lane)).filter((n) => n.endsWith('.json')).length
  } catch {
    return 0
  }
}

export function facts(f) {
  const board = boardOf(f)
  const tmux = [WATCHDOG, ...LANES.map((l) => l.tmux)]
  const up = new Set(tmux.filter((name) => tmuxWorld.has(name)))
  const folders = Object.fromEntries(QUEUE_FOLDERS.map((lane) => [lane, waiting(lane)]))
  const names = (() => {
    try {
      return readdirSync(f.s)
    } catch {
      return []
    }
  })()
  return { now: new Date(), watchdogLook: mtime(join(f.s, '.watchdog-up')), up, files: new Set(names.filter((n) => SWITCH.test(n))),
    lines: pastLines(f.log), lastLook: iso(readText(join(f.s, '.progress-seen')).trim()), health: readJson(join(f.s, 'health.json')) ?? {},
    folders, board }
}
