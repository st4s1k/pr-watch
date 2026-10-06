// The Jira card's own read (read.py --jira): on a 2-minute timer of its own (read.py caches its answers), never
// holding up the board's read, since a cold Jira takes about 15 s; and its "mark read" button, whose record is kept in
// $.store for every session. register.tsx asks for a read through wire.refreshJira after a pick.
import type { EngineInterface, On } from 'claude-code'
import { statusLine } from './lines.ts'
import type { Jira } from './model.ts'
import { board, jira, PANE, wire } from './state.ts'

const JIRA_EVERY_MS = 2 * 60 * 1000
const SEEN_KEY = 'jiraSeen'

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))
const failed = (text: string): Jira => ({ ok: false, why: 'Jira read failed: ' + text, tickets: [], events: [], new: 0 })

async function readJira($: EngineInterface) {
  const asked = board.pinned
  try {
    const argv = ['/usr/bin/python3', board.reader, '--jira', '--cwd', board.cwd, '--jira-seen', JSON.stringify(jira.seen)]
    if (board.pinned) argv.push('--key', board.pinned)
    const r = await $.process.run(argv, { cwd: board.cwd, timeoutMs: 120000 })
    if (asked !== board.pinned) return         // a pick came meanwhile: this answer is the last story's
    jira.last = r.exitCode === 0 ? JSON.parse(r.stdout) as Jira : failed(r.stderr.trim().split('\n').pop() || 'exit ' + r.exitCode)
  } catch (err) {
    jira.last = failed(message(err))
  }
  $.ui.status(board.problem || statusLine(board.data, jira.last))
  $.ui.invalidate('ui.render')
}

function refreshJira($: EngineInterface) {
  if (!jira.inflight) jira.inflight = readJira($).finally(() => { jira.inflight = null })
  return jira.inflight
}

export function registerJira(on: On) {
  // Outermost (registered before register.tsx's own): its start runs inside next and says whether this is a service repo
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (!board.reader) return result
    try {
      const saved = await $.store.get(SEEN_KEY)
      if (saved && typeof saved === 'object') jira.seen = saved as Record<string, string>
    } catch {
      // none kept yet
    }
    wire.refreshJira = () => { refreshJira($) }
    $.clock.every(JIRA_EVERY_MS, () => { if (board.known) refreshJira($) })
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
