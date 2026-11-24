// The hand pause: the Pause / Resume button in the story card's head. The board never pauses by itself (the maintainer,
// 2026-11-09: "ticketboard refresh should never stop, just backoff"; the program's pace.rs). Paused, the board makes no
// Jira, GitHub, URL or local read: the timers in register.tsx, jira.ts and checks.ts look at idle() (state.ts). Resume reads
// once at once and starts again at the lowest waits; opening the pane while paused reads once to show fresh data
// (register.tsx). The pause belongs to this session's board: it is kept in $.store under paused:<session id> with by: 'hand',
// for a reload or a resume (the maintainer, 2026-11-08: "its per ticket board backoff and pause"); a record without
// by: 'hand' is 0.42.0's two-hour auto-pause and is dropped. A session whose board was never opened (board.active) has no pause.
import type { EngineInterface, On } from 'claude-code'
import { board, pace, PANE, press, sessionOf, settle, shown, startWaits, wire } from './state.ts'
import { PACE_EVERY_MS } from './timing.ts'

const PAUSED_KEY = 'paused:'                 // + the session id

// The pause, as kept in $.store for every session: whether, and since when. A record without `by: 'hand'` is an old
// auto-pause (0.42.0 to 0.44.0) and counts as not paused
export type Pause = { on: boolean; since: number }
export function parsePause(raw: unknown): Pause {
  const r = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {}
  return { on: r.on === true && r.by === 'hand', since: typeof r.since === 'number' ? r.since : 0 }
}

// Kept for this board, once the session's id is known
const keep = ($: EngineInterface, on: boolean, since: number) => (sessionOf() ? $.store.set(PAUSED_KEY + sessionOf(), { on, since, by: 'hand' }).catch(() => {}) : Promise.resolve())

// Paused or resumed here: the waits start over, the pane and the status line say so
async function apply(now: number, paused: boolean, since: number) {
  await settle(null, false)
  pace.paused = paused
  pace.since = since
  startWaits(now)
  pace.urlsDue = 0                            // Resume: the URLs are read at once
}

async function stop($: EngineInterface, now: number) {
  pace.busy = true
  try {
    await apply(now, true, now)
    $.ui.status(shown())
    $.ui.invalidate('ui.render')
    await keep($, true, pace.since)
  } finally {
    pace.busy = false
  }
}

async function go($: EngineInterface, now: number) {
  pace.busy = true
  try {
    await apply(now, false, 0)
    await keep($, false, 0)
    $.ui.status(shown())
    $.ui.invalidate('ui.render')
  } finally {
    pace.busy = false
  }
  wire.refresh(true)                          // once, at once: GitHub past its cache, then Jira
  wire.refreshJira(true)
}

// Every 5 seconds, until it is found: the pause this session's board kept, once its id is known
async function look($: EngineInterface) {
  if (pace.busy) return
  const id = sessionOf()
  const now = await $.clock.now()
  if (id && pace.loadedFor !== id) {
    pace.loadedFor = id
    const stored = parsePause(await $.store.get(PAUSED_KEY + id).catch(() => null))
    if (stored.on) await apply(now, true, stored.since)
  }
}

export function registerPause(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (!board.service) return result
    await settle(null, false)                 // the waits start at the lowest
    Object.assign(pace, { busy: false, loadedFor: '', closedDue: 0 })
    $.clock.every(PACE_EVERY_MS, () => { void look($).catch(() => {}) })
    return result
  })

  // The button; any other press on the pane takes the waits back to their lowest (state.ts press) and goes on. The press
  // does not wait for the program's answer, but the read it causes does (register.tsx read)
  on('ui.press', { plugin: 'ticketboard', requestId: PANE }, async ($, e, next) => {
    const now = await $.clock.now()
    if (e.element === 'pause') {
      if (pace.paused) await go($, now)
      else await stop($, now)
      return { element: e.element }
    }
    void press(now)
    return next(e)
  })
}
