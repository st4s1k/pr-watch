// What holds a runner, in one file and one answer (the maintainer, 2026-10-27, "one writer keeps it all, one reader
// answers held, by whom, why"). state/holds.json is written by runner/ts/control.ts only; held() is the one reader the
// runners, the watchdog and the board ask. Three words: paused (by you, stops now, goes on at Resume), stopped (by you,
// after this item; by a rule: a restart on new code) and waiting (by a rule, with its reason: the usage gate, the
// health check, bugs first, the Mac asleep, a loop switched off). The files of before (PAUSED, PAUSED-<lane>, STOP,
// STOP-<lane>, .off-<tmux>) are still read, for one release (runner/ts/holdmove.mjs moves them). Pure.
import { LANE_IDS, LANE_ROWS, laneBy, type LaneId } from './lanetable.ts'

export const HOLDS = 'holds.json'                   // in state/
export const STOPPED = 'STOPPED'                    // in state/: the board's Stop (runner/ts/stop.ts keeps its record)
export const ALL = 'all'                            // the top Pause, in paused
export const WATCHDOG_KEY = 'watchdog'              // the watchdog is no lane, but it can be switched off
export const oldPauseAt = (state: string) => `PAUSE-AT-${state}`   // the "pause here" file of before: the lane's mark now
export const OFF_WHY = 'switched off: start turns it on'

export type Stop = { at: string; why: string }      // why '' : by you; else the rule ("a restart on new code")
export type Holds = {
  paused: Record<string, string>                    // lane id or ALL → since when
  stopped: Record<string, Stop>                     // lane id → stopped after its item
  waiting: Record<string, string>                   // lane id (or WATCHDOG_KEY) → why
}
export type Held = { held: 'paused' | 'stopped' | 'waiting' | 'running'; by: 'you' | 'rule' | ''; why: string }
export type Kind = keyof Holds

const WATCHDOG_TMUX = 'pr-watch-watchdog'
const RUNNER_ROWS = LANE_ROWS.filter((r) => r.kind === 'runner')
const PAUSE_ROWS = LANE_ROWS.filter((r) => r.kind === 'runner' || r.kind === 'job')
const stopName = (env: string) => (env ? `STOP-${env}` : 'STOP')
const offName = (tmux: string) => `.off-${tmux}`
const OFFS: [string, string][] = [...LANE_ROWS.map((r) => [r.id, offName(r.tmux)] as [string, string]),
  [WATCHDOG_KEY, offName(WATCHDOG_TMUX)]]

// Every file in state/ that is a hold, new or old
export const HOLD_NAMES = [...new Set([HOLDS, STOPPED, LANE_IDS, 'PAUSED', ...PAUSE_ROWS.flatMap((r) => [`PAUSED-${r.state}`, `PAUSED-${r.id}`]),
  ...RUNNER_ROWS.map((r) => stopName(r.env)), ...OFFS.map(([, name]) => name)])]

// The old files that said this hold (<moved>: the files are named by the ids, LANE_IDS), to take away with it
export function oldNames(kind: Kind, key: string, moved: boolean): string[] {
  if (kind === 'paused') {
    const row = laneBy('id', key)
    return key === ALL ? ['PAUSED'] : row ? [`PAUSED-${moved ? row.id : row.state}`] : []
  }
  if (kind === 'stopped') return RUNNER_ROWS.filter((r) => r.id === key).map((r) => stopName(r.env))
  return OFFS.filter(([id]) => id === key).map(([, name]) => name)
}

const record = (value: unknown): Record<string, unknown> =>
  value && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, unknown>) : {}

// holds.json's text as holds: what is not shaped right is left out
export function parseHolds(text: string | null): Holds {
  let json: unknown = null
  try {
    json = JSON.parse(text ?? '')
  } catch { /* none, or no JSON */ }
  const h: Holds = { paused: {}, stopped: {}, waiting: {} }
  for (const [k, v] of Object.entries(record(record(json).paused))) if (typeof v === 'string') h.paused[k] = v
  for (const [k, v] of Object.entries(record(record(json).waiting))) if (typeof v === 'string') h.waiting[k] = v
  for (const [k, v] of Object.entries(record(record(json).stopped))) {
    const s = record(v)
    h.stopped[k] = { at: typeof s.at === 'string' ? s.at : '', why: typeof s.why === 'string' ? s.why : '' }
  }
  return h
}

// The holds: holds.json, and any old file still there, merged in (never over what holds.json says). <texts>: each
// HOLD_NAMES file's text, null when it is not there
export function holdsFrom(texts: Record<string, string | null>): Holds {
  const h = parseHolds(texts[HOLDS] ?? null)
  const has = (name: string) => (texts[name] ?? null) !== null
  const moved = has(LANE_IDS)
  if (has('PAUSED')) h.paused[ALL] ??= texts.PAUSED!.trim()
  for (const r of PAUSE_ROWS) {
    const text = texts[`PAUSED-${moved ? r.id : r.state}`] ?? null
    if (text !== null) h.paused[r.id] ??= text.trim()
  }
  for (const r of RUNNER_ROWS) if (has(stopName(r.env))) h.stopped[r.id] ??= { at: '', why: '' }
  for (const [id, name] of OFFS) if (has(name)) h.waiting[id] ??= OFF_WHY
  return h
}

// The holds as <read> finds them (a file's text, null when it is not there), and the Stop's record
export function holdsRead(read: (name: string) => string | null): { holds: Holds; stopped: string } {
  const texts: Record<string, string | null> = {}
  for (const name of HOLD_NAMES) texts[name] = read(name)
  const stopped = texts[STOPPED] ?? null
  return { holds: holdsFrom(texts), stopped: stopped === null ? '' : stopped || '\n' }   // an empty file is a Stop too
}

// Held, by whom, why. <stopped>: state/STOPPED's text ('' none). The order: the Stop of everything, the lane's own
// stop, a Pause (the top one holds the runners; the tests job only its own), a wait, else running
export function held(h: Holds, stopped: string, lane: LaneId): Held {
  const row = laneBy('id', lane)
  if (stopped !== '') return { held: 'stopped', by: 'you', why: '' }
  const stop = h.stopped[lane]
  if (stop) return { held: 'stopped', by: stop.why ? 'rule' : 'you', why: stop.why }
  if ((row?.kind === 'runner' && ALL in h.paused) || lane in h.paused) return { held: 'paused', by: 'you', why: '' }
  const why = h.waiting[lane]
  if (why !== undefined) return { held: 'waiting', by: 'rule', why }
  return { held: 'running', by: '', why: '' }
}

// The words for a status line: "paused by you", "stopped: a restart on new code", "waiting: <why>"
export const heldWords = (x: Held) => x.held === 'running' ? 'running' : x.by === 'you' ? `${x.held} by you` : `${x.held}: ${x.why}`
