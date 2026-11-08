// The pause: the Pause / Resume button in the story card's head, and the same stop by itself after two hours with nothing
// changed (backoff.ts). Paused, the board makes no Jira, GitHub, URL or local read: the timers in register.tsx, jira.ts and
// checks.ts look at pace.paused. Resume reads once at once and starts again at 30 s; opening the pane while paused reads
// once to show fresh data (register.tsx). The pause is kept in $.store, for every session, and a session takes up a change
// another one made within 5 seconds. The time of the last change is kept there too, so that a session that saw none does not
// pause the ones that did.
import type { EngineInterface, On } from 'claude-code'
import { BASE_MS, fresh, parsePause, quiet } from './backoff.ts'
import { board, pace, PANE, press, shown, wire } from './state.ts'
import { PACE_EVERY_MS } from './timing.ts'

const PAUSED_KEY = 'paused'
const CHANGED_KEY = 'changedAt'

// Paused or resumed here: the pace starts over, the pane and the status line say so
function apply(now: number, paused: boolean, since: number) {
  Object.assign(pace, fresh(now))
  pace.paused = paused
  pace.since = since
  pace.jiraDue = board.nextCheck = pace.closedDue = now + BASE_MS
}

async function stop($: EngineInterface, now: number) {
  pace.busy = true
  try {
    apply(now, true, pace.changedAt)
    $.ui.status(shown())
    $.ui.invalidate('ui.render')
    await $.store.set(PAUSED_KEY, { on: true, since: pace.since }).catch(() => {})
  } finally {
    pace.busy = false
  }
}

async function go($: EngineInterface, now: number) {
  pace.busy = true
  try {
    apply(now, false, 0)
    await $.store.set(PAUSED_KEY, { on: false, since: 0 }).catch(() => {})
    await $.store.set(CHANGED_KEY, now).catch(() => {})
    pace.kept = now
    $.ui.status(shown())
    $.ui.invalidate('ui.render')
  } finally {
    pace.busy = false
  }
  wire.refresh(true)                          // once, at once: GitHub past its cache, then Jira
  wire.refreshJira(true)
}

// Every 5 seconds: what another session did, a change of this one's kept, and two quiet hours
async function look($: EngineInterface) {
  if (pace.busy) return
  const now = await $.clock.now()
  const stored = parsePause(await $.store.get(PAUSED_KEY).catch(() => null))
  const changed = await $.store.get(CHANGED_KEY).catch(() => null)
  if (typeof changed === 'number' && changed > pace.changedAt) pace.changedAt = changed
  if (stored.on !== pace.paused) {
    if (stored.on) {
      apply(now, true, stored.since)
      $.ui.status(shown())
      $.ui.invalidate('ui.render')
    } else await go($, now)
    return
  }
  if (pace.paused) return
  if (pace.changedAt > pace.kept && !pace.busy) {
    pace.kept = pace.changedAt
    await $.store.set(CHANGED_KEY, pace.changedAt).catch(() => {})
  }
  if (quiet(now, pace.changedAt)) await stop($, now)
}

export function registerPause(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (!board.service) return result
    const now = await $.clock.now()
    Object.assign(pace, fresh(now), { busy: false, kept: 0, closedDue: 0 })      // a session start begins the quiet time
    const stored = parsePause(await $.store.get(PAUSED_KEY).catch(() => null))
    pace.paused = stored.on
    pace.since = stored.since
    $.clock.every(PACE_EVERY_MS, () => { void look($).catch(() => {}) })
    return result
  })

  // The button; any other press on the pane takes the waits back to 30 s (state.ts press) and goes on
  on('ui.press', { plugin: 'ticketboard', requestId: PANE }, async ($, e, next) => {
    const now = await $.clock.now()
    if (e.element === 'pause') {
      if (pace.paused) await go($, now)
      else await stop($, now)
      return { element: e.element }
    }
    press(now)
    return next(e)
  })
}
