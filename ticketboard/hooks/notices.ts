// What the board tells the session, as the plugin's message, a turn of its own once the session is idle:
// - a merged PR of the story (the maintainer, 2026-10-07: "ticketboard should notify session when a PR is merged"): a
//   PR seen open that a later read shows merged;
// - a linked ticket's new status (2026-10-13: "any change in status of those tickets, even if they're not mine, should
//   notify the session", then "the ticket workflow can update statuses of the tickets it works on, I'm interested in
//   tickets that are dependencies"): a ticket the story or a subtask links to in Jira, seen with one status and read
//   later with another. The story and its subtasks are not told.
// The first read only learns, so a reload or a pick tells nothing old. Sent from this file's own timer, because a read
// can run inside /ticketboard's command hook.
import type { EngineInterface, On } from 'claude-code'
import type { Data, Jira } from './model.ts'
import { board, jira } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'

// The PRs open now (by URL), and a notice for each PR that was open before and is merged now. Pure.
export function merges(open: ReadonlySet<string>, data: Data | null): { open: Set<string>; said: string[] } {
  if (!data || !data.ok) return { open: new Set(open), said: [] }
  const now = new Set<string>()
  const said: string[] = []
  for (const s of data.subtasks) {
    for (const p of s.prs) {
      if (p.state === 'OPEN') now.add(p.url)
      if (p.state !== 'MERGED' || !open.has(p.url)) continue
      const repo = p.url.split('/').slice(-3, -2)[0] || ''
      const waited = [...new Set(data.subtasks.filter((x) => new RegExp('#' + p.number + '\\b').test(x.waits)).map((x) => x.key))]
      said.push(`PR #${p.number} in ${repo} (${s.key}: ${p.title}) is merged into ${p.base}.` +
        (waited.length ? ' ' + waited.join(', ') + ' waited for it.' : ''))
    }
  }
  return { open: now, said: [...new Set(said)] }
}

// The linked tickets' statuses, for the story they were read for
export type Known = { story: string; status: Map<string, string> }

// The linked tickets' statuses now, and a notice for each one seen before with another status; who moved it when the
// card's news says. Another story's card only learns. Pure.
export function moves(known: Known, card: Jira | null): { known: Known; said: string[] } {
  if (!card || !card.ok || !card.story) return { known, said: [] }
  const status = new Map<string, string>()
  const said: string[] = []
  for (const t of card.tickets) {
    if (t.rel !== 'linked') continue
    status.set(t.key, t.status)
    const was = card.story === known.story ? known.status.get(t.key) : undefined
    if (was === undefined || was === t.status) continue
    const by = card.events.filter((e) => e.key === t.key && e.what.startsWith('status: ') && e.what.endsWith('→ ' + t.status)).at(-1)
    said.push(`${t.key}${t.summary ? ' (' + t.summary + ')' : ''} moved from ${was} to ${t.status}${by ? ', by ' + by.who : ''}.` +
      ` ${t.via || card.story} links it as "${t.how || 'linked'}".`)
  }
  return { known: { story: card.story, status }, said }
}

async function tell($: EngineInterface, text: string) {
  try {
    const r = await $.prompt.submit({ text })
    if (r && r.drop) $.ui.toast('Claude did not get the notice "' + text + '" (' + r.drop + ').')
  } catch (err) {
    $.ui.toast('Claude did not get the notice "' + text + '" (' + message(err) + ').')
  }
}

export function registerNotices(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    let seen: Data | null = null
    let open = new Set<string>()
    let card: Jira | null = null
    let known: Known = { story: '', status: new Map() }
    $.clock.every(TICK_MS, async () => {
      if (board.away) return                           // a session that only looks at the story is not told
      const said: string[] = []
      if (board.data !== seen) {
        seen = board.data
        const found = merges(open, seen)
        open = found.open
        said.push(...found.said)
      }
      if (jira.last !== card) {
        card = jira.last
        const found = moves(known, card)
        known = found.known
        said.push(...found.said)
      }
      for (const text of said) await tell($, text)
    })
    return next(e)
  })
}
