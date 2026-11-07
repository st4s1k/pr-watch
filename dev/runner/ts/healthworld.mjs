// What run-queue.sh health reads (runner/ts/devhealth.ts's Facts), for real and read only: the switches in state/, the
// tmux sessions, the watchdog's last look, queue.log, the maintainer's last look at the board, state/health.json, the
// queue folders' counts, and the board's own read (the Rust program, boardread.mjs: --peek never moves the maintainer's look).
// The board first, tmux and the folders right after: they change least in between.
import { readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { iso } from '../../devboard/hooks/reader/clock.ts'
import { boardRead } from './boardread.mjs'
import { heldNow } from './waitsworld.mjs'
import { RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { LANES } from '../../devboard/hooks/reader/watchlanes.ts'
import { buildersOf } from './builders.ts'
import { HEALTH, WATCHDOG } from './control.ts'
import { pastLines } from './logrotateworld.mjs'
import { folder } from './queuedir.mjs'
import { tmuxWorld } from './tmux.mjs'
import { readJson, readText } from './world.mjs'

const QUEUE_FOLDERS = RUNNERS.map((r) => r.folder)

// The board's data, else why not (one line)
export function boardOf(f) {
  const { data, why } = boardRead(f.t)
  return data ?? why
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
  const tmux = [WATCHDOG, HEALTH, ...LANES.map((l) => l.tmux)]
  const up = new Set(tmux.filter((name) => tmuxWorld.has(name)))
  const folders = Object.fromEntries(QUEUE_FOLDERS.map((lane) => [lane, waiting(lane)]))
  const names = (() => {
    try {
      return readdirSync(f.s)
    } catch {
      return []
    }
  })()
  return { now: new Date(), watchdogLook: mtime(join(f.s, '.watchdog-up')), up, ...heldNow(f), restarts: new Set(names.filter((n) => n.startsWith('.restart-')).map((n) => n.slice(9))),
    lines: pastLines(f.log), lastLook: iso(readText(join(f.s, '.progress-seen')).trim()), health: readJson(join(f.s, 'health.json')) ?? {}, logsDay: readText(join(f.s, '.logs-day')).trim(),
    builders: buildersOf(readText(join(f.s, 'sessions.json')), 'refactor'), folders, board }
}
