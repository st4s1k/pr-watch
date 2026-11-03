// The Jira card's own read (the reader's jiraOnly): on a 2-minute timer of its own (Jira's answers cached), never
// holding up the board's read, since a cold Jira takes about 15 s; and its "mark read" button, whose record is kept in
// $.store for every session. register.tsx asks for a read through wire.refreshJira after a pick, and a fresh one on Refresh.
import type { EngineInterface, On } from 'claude-code'
import { statusLine } from './lines.ts'
import type { Jira } from './model.ts'
import { jiraOnly } from './reader/build.ts'
import { makeFacts } from './reader/real.ts'
import { board, jira, PANE, wire } from './state.ts'
import { message } from './text.ts'

const JIRA_EVERY_MS = 2 * 60 * 1000
const SEEN_KEY = 'jiraSeen'

const failed = (text: string): Jira => ({ ok: false, why: 'The board could not read Jira (' + text + '). It asks again in 2 minutes.', tickets: [], events: [], new: 0 })

let fresh = false                            // Refresh pressed: the next read skips the 2-minute cache

async function readJira($: EngineInterface) {
  const asked = board.pinned
  const skip = fresh
  fresh = false
  try {
    const card = await jiraOnly(makeFacts(wire.io!, skip), board.cwd, board.pinned, board.tickets, jira.seen)
    if (asked !== board.pinned) return         // a pick came meanwhile: this answer is the last story's
    jira.last = card
  } catch (err) {
    jira.last = failed(message(err))
  }
  $.ui.status(board.problem || statusLine(board.data, jira.last))
  $.ui.invalidate('ui.render')
}

function refreshJira($: EngineInterface, now = false) {
  if (now) fresh = true
  if (jira.inflight) jira.again = true      // a pick while one runs: its answer is the last story's, dropped; read again
  else jira.inflight = (async () => { do { jira.again = false; await readJira($) } while (jira.again) })().catch(() => {}).finally(() => { jira.inflight = null })
  return jira.inflight
}

export function registerJira(on: On) {
  // Outermost (registered before register.tsx's own): its start runs inside next and says whether the board runs here
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (!board.service) return result
    try {
      const saved = await $.store.get(SEEN_KEY)
      if (saved && typeof saved === 'object') jira.seen = saved as Record<string, string>
    } catch {
      // none kept yet
    }
    wire.refreshJira = (now = false) => { void refreshJira($, now) }
    $.clock.every(JIRA_EVERY_MS, () => { if (board.known) void refreshJira($) })
    if (board.known) $.clock.after(3000, () => refreshJira($))
    return result
  })

  // "mark read": everything on the card now counts as seen, for every session
  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: 'jira-seen' }, async ($, e) => {
    for (const t of (jira.last && jira.last.tickets) || []) jira.seen = { ...jira.seen, [t.key]: t.updated }
    try {
      await $.store.set(SEEN_KEY, jira.seen)
    } catch {
      // kept for this session only
    }
    await refreshJira($)
    return { element: e.element }
  })
}
