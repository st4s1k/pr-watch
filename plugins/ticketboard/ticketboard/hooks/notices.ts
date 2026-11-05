// What the board tells the session, as the plugin's message, a turn of its own once the session is idle:
// - a merged PR of the story (the maintainer, 2026-10-07: "ticketboard should notify session when a PR is merged"): a
//   PR seen open that a later read shows merged;
// - a linked ticket's new status (2026-10-13: "any change in status of those tickets, even if they're not mine, should
//   notify the session", then "the ticket workflow can update statuses of the tickets it works on, I'm interested in
//   tickets that are dependencies"): a ticket the story or a subtask links to in Jira, seen with one status and read
//   later with another. The story and its subtasks are not told;
// - a linked ticket's PR, in any repo (ABC-4766-pricing, 2026-10-13: a blocker's code merges in another team's repo and
//   its deploy puts it in dev, while its Jira status says so late or never): one that opens, merges or closes, and a
//   merged one's deploy run on its base that ends green or red.
// - a new comment that waits for an answer, on the story's PRs or in Jira (comments.ts; 2026-11-05): the first read of a
//   session tells the open ones once, a reload with its store only the new ones.
// - a required check of the story's open PRs that turns red, green or skipped on a head, and a merged PR's deploy run on
//   its base that ends (checknews.ts; 2026-11-05): once each, the first read of a session tells only the red ones.
// The first read of the merges and the linked tickets only learns, so a reload or a pick tells nothing old. Sent from this file's own timer, because a read
// can run inside /ticketboard's command hook.
import type { EngineInterface, On } from 'claude-code'
import { checkNews } from './checknews.ts'
import { commentNews } from './comments.ts'
import type { Data, Jira, LinkedPr } from './model.ts'
import { board, jira, sessionOf, wire } from './state.ts'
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

// The linked tickets' statuses and their PRs' states (ticket key → PR URL → state), for the story they were read for
export type Known = { story: string; status: Map<string, string>; prs: Map<string, Map<string, string>> }

const MERGED = ['merged', 'deploying', 'deployed', 'deploy failed']

// What a PR did between two reads, in a few words; '' when nothing to tell (merged → deploying). Pure.
export function prNews(was: string | undefined, pr: LinkedPr): string {
  if (was === pr.state) return ''
  const merged = MERGED.includes(pr.state) && !MERGED.includes(was || '') ? 'is merged into ' + pr.base : ''
  const deploy = pr.state === 'deployed' ? `its deploy run on ${pr.base} ended green`
    : pr.state === 'deploy failed' ? `its deploy run on ${pr.base} failed: ${pr.run}` : ''
  if (merged || deploy) return [merged, deploy].filter(Boolean).join(', and ')
  return pr.state === 'open' ? (was ? 'is open again' : 'is a new PR, open') : pr.state === 'closed' ? 'is closed without merging' : ''
}

// The linked tickets' statuses and PRs now, and a notice for each status or PR seen before that changed; who moved a
// status when the card's news says. Another story's card, and a ticket's first PRs, only learn; a ticket whose PRs
// GitHub did not answer keeps what was known. Pure.
export function moves(known: Known, card: Jira | null): { known: Known; said: string[] } {
  if (!card || !card.ok || !card.story) return { known, said: [] }
  const same = card.story === known.story
  const status = new Map<string, string>()
  const prs = new Map<string, Map<string, string>>()
  const said: string[] = []
  for (const t of card.tickets) {
    if (t.rel !== 'linked') continue
    const link = ` ${t.via || card.story} links ${t.key} as "${t.how || 'linked'}".`
    status.set(t.key, t.status)
    const was = same ? known.status.get(t.key) : undefined
    if (was !== undefined && was !== t.status) {
      const by = card.events.filter((e) => e.key === t.key && e.what.startsWith('status: ') && e.what.endsWith('→ ' + t.status)).at(-1)
      said.push(`${t.key}${t.summary ? ' (' + t.summary + ')' : ''} moved from ${was} to ${t.status}${by ? ', by ' + by.who : ''}.` + link)
    }
    const before = same ? known.prs.get(t.key) : undefined
    if (!t.prs) {
      if (before) prs.set(t.key, before)
      continue
    }
    prs.set(t.key, new Map(t.prs.map((p) => [p.url, p.state])))
    for (const p of before ? t.prs : []) {
      const news = prNews(before!.get(p.url), p)
      if (news) said.push(`${t.key}'s PR #${p.number} in ${p.repo} (${p.title}) ${news}.` + link)
    }
  }
  return { known: { story: card.story, status, prs }, said }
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
    let known: Known = { story: '', status: new Map(), prs: new Map() }
    let told: string[] | null = null                   // the comments told to this session, from $.store comments:<session id>
    let seenCi: string[] | null = null                 // the CI news told to this session, from $.store ci:<session id>
    let loaded = ''                                    // the session whose lists those are
    let heard: [Data | null, Jira | null] = [null, null]
    let hearing = false
    wire.tell = (text) => tell($, text)                // checks.ts tells through it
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
      const id = sessionOf()
      if (id && !hearing && (loaded !== id || board.data !== heard[0] || jira.last !== heard[1])) {
        hearing = true                                 // a tick comes every second; the store is read once, then this runs alone
        try {
          if (loaded !== id) {
            const saved = await $.store.get('comments:' + id).catch(() => null)
            told = Array.isArray(saved) ? saved.map(String) : null
            const savedCi = await $.store.get('ci:' + id).catch(() => null)
            seenCi = Array.isArray(savedCi) ? savedCi.map(String) : null
            loaded = id
          }
          heard = [board.data, jira.last]
          const found = commentNews(board.data, jira.last, told)
          if (found.told && found.told.length !== told?.length) await $.store.set('comments:' + id, found.told).catch(() => {})
          told = found.told
          if (found.text) said.push(found.text)
          const ci = checkNews(board.data, seenCi)
          if (ci.told && ci.told.length !== seenCi?.length) await $.store.set('ci:' + id, ci.told).catch(() => {})
          seenCi = ci.told
          if (ci.text) said.push(ci.text)
        } finally {
          hearing = false
        }
      }
      for (const text of said) await tell($, text)
    })
    return next(e)
  })
}
